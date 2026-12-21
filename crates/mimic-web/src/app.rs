//! The emulator as the web page drives it: files the user uploaded (ROMs,
//! disks, tapes, cartridges; nothing is bundled, golden rule 6), one
//! running machine, its picture as RGBA, its sound as float samples and
//! browser input mapped through `mimic-input` (W3C `KeyboardEvent.code`
//! names, standard gamepad buttons).
//!
//! Plain Rust without any browser API, so it runs in native tests too;
//! [`crate::abi`] exports it to JavaScript.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use mimic_core::input::{InputEvent, InputTarget, TimedInput};
use mimic_core::media::{MediaKind, SlotId};
use mimic_core::registry::MachineConfig;
use mimic_core::{ControlId, DebugHooks, FrameRef, Machine, ResetKind, StopReason};
use mimic_input::{Axis, Button, HostEvent, Mapper, Profile};
use video_crt::field::{Deinterlace, FieldStage};

/// Longest a frame may run before `run_frame` gives up (a stuck machine
/// must not hang the page).
const MAX_FRAME_STEPS: usize = 4;

/// Machine frames per `run_frame` while pasted text is being typed.
const PASTE_WARP: usize = 8;

pub struct Running {
    pub id: String,
    pub(crate) machine: Box<dyn Machine>,
    mapper: Mapper,
    /// Freezes (cheats) live here, as in the debug session.
    pub(crate) hooks: DebugHooks,
    fields: FieldStage,
    /// Monitor profile (`None`: raw pixels).
    crt: Option<video_crt::Profile>,
    /// The page draws the CRT stage with WebGL: the picture is then the
    /// signal stage's output at source size and `params` the shader's
    /// uniform (`video_crt::gpu::params`).
    gpu: bool,
    params: [f32; 20],
    /// Phosphor persistence history of the CRT path (not machine state).
    history: video_crt::Crt,
    /// The phosphor of vector displays (the Vectrex; not machine state).
    vectors: video_crt::phosphor::VectorPhosphor,
    /// The picture in front of the screen (the Vectrex's sheets) and
    /// whether the `overlay` command chose it (else it follows the
    /// cartridge).
    overlay: Option<video_crt::overlay::Overlay>,
    overlay_fixed: bool,
    /// A light pen/gun takes the pointer; a mouse-like device the captured mouse.
    wants_pointer: bool,
    wants_mouse: bool,
    rgba: Vec<u8>,
    width: u32,
    height: u32,
    aspect: f64,
    samples: Vec<i16>,
    audio: Vec<f32>,
    /// The uploaded file in each slot (by slot id), for the page's lists.
    mounted: BTreeMap<u8, String>,
    /// Pasted text on its way to the machine's keyboard.
    feed: mimic_core::input::TextFeed,
}

#[derive(Default)]
pub struct WebEmu {
    /// Uploaded files by path (`roms/c64/kernal.bin`, `game.d64`).
    pub(crate) files: BTreeMap<String, Vec<u8>>,
    pub running: Option<Running>,
    /// The page has WebGL and draws the CRT stage itself.
    pub gpu: bool,
    /// A cheat search in progress.
    pub(crate) search: Option<mimic_cheats::search::Search>,
}

fn kind_name(k: MediaKind) -> &'static str {
    match k {
        MediaKind::Disk => "disk",
        MediaKind::Tape => "tape",
        MediaKind::Cartridge => "cartridge",
        MediaKind::Program => "program",
        MediaKind::Cards => "cards",
        MediaKind::BatteryRam => "battery",
    }
}

fn kind_from(name: &str) -> Option<MediaKind> {
    match name {
        "disk" => Some(MediaKind::Disk),
        "tape" => Some(MediaKind::Tape),
        "cartridge" | "cart" => Some(MediaKind::Cartridge),
        "program" | "prg" => Some(MediaKind::Program),
        "cards" | "deck" => Some(MediaKind::Cards),
        "battery" | "srm" => Some(MediaKind::BatteryRam),
        _ => None,
    }
}

impl WebEmu {
    pub fn new() -> Self {
        Self::default()
    }

    /// Machines with their models and the ROMs they need.
    pub fn machines(&self) -> Value {
        let list: Vec<Value> = mimic_machines::registry()
            .entries()
            .iter()
            .map(|e| {
                let roms: Vec<Value> = media_backends::roms::specs(e.id)
                    .iter()
                    .map(|s| {
                        json!({"role": s.role, "size": s.size, "optional": s.optional,
                               "names": s.prefixes})
                    })
                    .collect();
                json!({"id": e.id, "name": e.name, "models": e.models, "videoFormats": e.video_formats, "roms": roms})
            })
            .collect();
        json!(list)
    }

    pub fn add_file(&mut self, path: &str, data: Vec<u8>) {
        self.files.insert(path.to_string(), data);
    }

    pub fn remove_file(&mut self, path: &str) {
        self.files.remove(path);
    }

    pub fn files(&self) -> Value {
        let list: Vec<Value> = self
            .files
            .iter()
            .map(|(p, d)| {
                let kind = media_backends::image::kind_for_name(p).map(kind_name);
                json!({"path": p, "size": d.len(), "kind": kind})
            })
            .collect();
        json!(list)
    }

    fn file(&self, path: &str) -> Result<Vec<u8>, String> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| format!("no uploaded file '{path}'"))
    }

    /// Start a machine: `{"machine", "model", "videoFormat", "options": {k: v}, "crt":
    /// profile|null, "media": [{"file", "kind"}]}`. ROMs come from the
    /// uploaded files (matched by name and size as in a ROM folder) unless
    /// `options.roms` is `stub`.
    pub fn start(&mut self, cfg: &Value) -> Result<Value, String> {
        let id = cfg["machine"]
            .as_str()
            .ok_or("machine missing")?
            .to_string();
        let mut config = MachineConfig {
            model: cfg["model"]
                .as_str()
                .filter(|m| !m.is_empty())
                .map(str::to_string),
            video_format: cfg["videoFormat"]
                .as_str()
                .and_then(mimic_core::frame::VideoStandard::parse),
            ..MachineConfig::default()
        };
        if let Some(opts) = cfg["options"].as_object() {
            for (k, v) in opts {
                let v = v.as_str().map_or_else(|| v.to_string(), str::to_string);
                config.options.insert(k.clone(), v);
            }
        }
        if !config.options.contains_key("roms") {
            let files: Vec<(String, Vec<u8>)> = self
                .files
                .iter()
                .map(|(p, d)| (p.clone(), d.clone()))
                .collect();
            config.roms = media_backends::roms::match_files(&files, &id)?;
        }
        let media: Vec<(String, MediaKind)> = cfg["media"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|m| {
                        let file = m["file"].as_str()?.to_string();
                        let kind = m["kind"]
                            .as_str()
                            .and_then(kind_from)
                            .or_else(|| media_backends::image::kind_for_name(&file))?;
                        Some((file, kind))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let registry = mimic_machines::registry();
        // Machines without a program slot take a program as a ROM role.
        let mut machine = registry.create(&id, &config).map_err(|e| e.to_string())?;
        for (file, kind) in &media {
            if *kind == MediaKind::Program && slot_of(machine.as_ref(), *kind, 0).is_none() {
                config.roms.insert("program".into(), self.file(file)?);
                machine = registry.create(&id, &config).map_err(|e| e.to_string())?;
            }
        }
        // A browser has no raw sockets: no network (the WiC64 and the
        // Ultimate command interface report "no network"). The UCI's DOS
        // folder is the uploaded files, in memory (writes stay there).
        if config.options.get("uci").is_some_and(|v| v == "on") {
            let mut folder = mimic_core::host::MemFileHost::new();
            for (name, data) in &self.files {
                if let Ok(path) = mimic_core::host::join_path("/", name) {
                    let _ = folder.insert(&path, data.clone());
                }
            }
            machine.attach_host(mimic_core::host::HostServices::new(
                None,
                Some(Box::new(folder)),
            ));
        }
        let mut used: BTreeMap<u8, usize> = BTreeMap::new();
        let mut mounted = BTreeMap::new();
        for (file, kind) in &media {
            if *kind == MediaKind::Program && slot_of(machine.as_ref(), *kind, 0).is_none() {
                continue;
            }
            // Each disk goes into the next free drive that takes it.
            let n = used.entry(*kind as u8).or_insert(0);
            let mut last = None;
            loop {
                let Some(slot) = slot_of(machine.as_ref(), *kind, *n) else {
                    return Err(last.unwrap_or_else(|| {
                        format!("{file}: {id} has no free {} slot", kind_name(*kind))
                    }));
                };
                *n += 1;
                match insert(machine.as_mut(), slot, &id, file, self.file(file)?) {
                    Ok(()) => {
                        mounted.insert(slot.0, file.clone());
                        break;
                    }
                    Err(e) => last = Some(e),
                }
            }
        }
        let cart = media
            .iter()
            .find(|(_, k)| *k == MediaKind::Cartridge)
            .map(|(f, _)| f.clone());
        let overlay = self.auto_overlay(&id, cart.as_deref());
        let crt = crt_profile(&id, cfg["crt"].as_str().unwrap_or(""))?;
        let profile = Profile::for_options(&id, &config.options);
        let wants_pointer = !profile.pointer.is_empty();
        let wants_mouse = !profile.mouse.is_empty();
        let mapper = Mapper::new(profile);
        self.running = Some(Running {
            id,
            machine,
            mapper,
            hooks: DebugHooks::new(),
            fields: FieldStage::new(Deinterlace::Weave),
            crt,
            gpu: self.gpu,
            params: [0.0; 20],
            history: video_crt::Crt::new(),
            vectors: video_crt::phosphor::VectorPhosphor::new(),
            overlay,
            overlay_fixed: false,
            wants_pointer,
            wants_mouse,
            rgba: Vec::new(),
            width: 0,
            height: 0,
            aspect: 1.0,
            samples: Vec::new(),
            audio: Vec::new(),
            feed: mimic_core::input::TextFeed::new(),
            mounted,
        });
        self.search = None;
        let r = self.running.as_mut().expect("just set");
        r.render();
        // The cheat database (uploaded cheat files) for the images.
        let mut games = Vec::new();
        for (file, _) in &media {
            let data = self.file(file)?;
            games.extend(self.cheats_for_image(&data)?);
        }
        let mut info = self.info();
        info["cheats"] = json!(games);
        Ok(info)
    }

    pub fn stop(&mut self) {
        self.running = None;
    }

    /// Slots, ports, controls, screens and the frame rate of the machine.
    pub fn info(&self) -> Value {
        let Some(r) = &self.running else {
            return json!({"running": false});
        };
        let m = r.machine.as_ref();
        let slots: Vec<Value> = m
            .media_slots()
            .iter()
            .map(|s| {
                json!({
                    "id": s.id.0,
                    "name": s.name,
                    "kind": kind_name(s.kind),
                    "inserted": s.inserted,
                    "file": if s.inserted { r.mounted.get(&s.id.0).cloned() } else { None },
                })
            })
            .collect();
        let ports: Vec<Value> = m
            .ports()
            .iter()
            .map(|p| json!({"id": p.id.0, "name": p.name, "kind": format!("{:?}", p.kind)}))
            .collect();
        json!({
            "running": true,
            "machine": r.id,
            "slots": slots,
            "ports": ports,
            "controls": controls_json(m),
            "fps": frame_rate(&m.framebuffer()),
            "width": r.width,
            "height": r.height,
            "aspect": r.aspect,
            "pointer": r.wants_pointer,
            "mouse": r.wants_mouse,
            "type": m.typed_keys("", m.now()).is_some(),
            "typing": r.feed.pending(),
        })
    }

    /// Type `text` on the machine's keyboard, behind text still waiting
    /// (the page's paste): line by line while the machine runs, at
    /// [`PASTE_WARP`] frames a call. The characters waiting afterwards.
    pub fn paste(&mut self, text: &str) -> Result<usize, String> {
        let r = self.running.as_mut().ok_or("no machine running")?;
        if r.machine.typed_keys("", r.machine.now()).is_none() {
            return Err("this machine cannot type text".into());
        }
        if !text.is_empty() && r.feed.push(text) == 0 {
            return Err("too much text".into());
        }
        Ok(r.feed.pending())
    }

    /// Drop the pasted text not yet typed; its length in characters.
    pub fn paste_cancel(&mut self) -> usize {
        self.running.as_mut().map_or(0, |r| {
            let n = r.feed.pending();
            r.feed.clear();
            n
        })
    }

    pub fn run_frame(&mut self) -> Result<(), String> {
        let r = self.running.as_mut().ok_or("no machine running")?;
        // While pasted text goes in (through the keyboard buffer, or as
        // keys at some ten characters a second at the
        // machine's pace) every call runs several frames, without sound.
        let typing = r.feed.active(r.machine.now());
        let frames = if typing { PASTE_WARP } else { 1 };
        for _ in 0..frames {
            for ev in r.feed.feed(r.machine.as_mut()) {
                r.machine.input(ev);
            }
            let before = r.machine.now();
            for _ in 0..MAX_FRAME_STEPS {
                match r.machine.run_frame(&mut r.hooks) {
                    StopReason::FrameDone => break,
                    StopReason::Fault { device, reason } => {
                        return Err(format!("{} fault: {reason}", device.0))
                    }
                    // A jam is the guest's own doing: the picture stays.
                    _ => {}
                }
            }
            // The frame's length in cycles, for the keys' shortest times.
            r.mapper
                .set_frame(r.machine.now().0.saturating_sub(before.0));
        }
        r.render();
        r.samples.clear();
        let format = r.machine.audio(&mut r.samples);
        if typing {
            r.samples.clear();
        }
        let scale = 1.0 / 32768.0;
        if format.channels == 2 {
            r.audio
                .extend(r.samples.iter().map(|&s| f32::from(s) * scale));
        } else {
            for &s in &r.samples {
                let v = f32::from(s) * scale;
                r.audio.extend([v, v]);
            }
        }
        // Keep at most ~0.5 s if nobody takes it.
        let max = 2 * 24_000;
        if r.audio.len() > max {
            let cut = r.audio.len() - max;
            r.audio.drain(..cut);
        }
        Ok(())
    }

    /// How the picture is shown: the width of a picture pixel against its
    /// height, and the size the picture stands for (0.5 for the CRT path's
    /// picture, which has two rows per field line), recomputed every frame.
    pub fn frame_shape(&self) -> (f64, f64) {
        self.running.as_ref().map_or((1.0, 1.0), |r| {
            (r.aspect, if r.crt.is_some() { 0.5 } else { 1.0 })
        })
    }

    /// Whether the page draws the CRT stage with WebGL (set once the page
    /// has a context; takes effect with the next frame).
    pub fn set_gpu(&mut self, on: bool) {
        self.gpu = on;
        if let Some(r) = &mut self.running {
            r.gpu = on;
            r.history = video_crt::Crt::new();
            r.render();
        }
    }

    /// The CRT shader's parameters for the current picture, when the page
    /// is to draw the CRT stage (`gpu` and a monitor profile); `None` when
    /// the picture is final. The output size is in `params[2..4]`.
    pub fn crt_params(&self) -> Option<&[f32; 20]> {
        self.running
            .as_ref()
            .filter(|r| r.gpu && r.crt.is_some())
            .map(|r| &r.params)
    }

    /// Switch the monitor of the running machine ("raw", "default" or a
    /// preset name); takes effect with the next frame.
    pub fn set_crt(&mut self, name: &str) -> Result<(), String> {
        let r = self.running.as_mut().ok_or("no machine running")?;
        r.crt = crt_profile(&r.id, name)?;
        r.history = video_crt::Crt::new();
        r.render();
        Ok(())
    }

    pub fn frame(&self) -> Option<(&[u8], u32, u32)> {
        self.running
            .as_ref()
            .map(|r| (r.rgba.as_slice(), r.width, r.height))
    }

    /// Stereo samples (interleaved, 48 kHz) since the last call.
    pub fn take_audio(&mut self) -> Vec<f32> {
        self.running
            .as_mut()
            .map(|r| std::mem::take(&mut r.audio))
            .unwrap_or_default()
    }

    fn host(&mut self, ev: HostEvent) {
        if let Some(r) = &mut self.running {
            let now = r.machine.now();
            for e in r.mapper.handle(&ev, now) {
                r.machine.input(e);
            }
        }
    }

    pub fn key(&mut self, code: &str, down: bool) {
        self.host(HostEvent::Key {
            code: code.to_string(),
            down,
        });
    }

    pub fn button(&mut self, pad: u8, name: &str, down: bool) -> bool {
        let Some(button) = Button::from_name(name) else {
            return false;
        };
        self.host(HostEvent::Button { pad, button, down });
        true
    }

    pub fn axis(&mut self, pad: u8, name: &str, value: f32) -> bool {
        let Some(axis) = Axis::from_name(name) else {
            return false;
        };
        self.host(HostEvent::Axis { pad, axis, value });
        true
    }

    pub fn mouse(&mut self, dx: i16, dy: i16, buttons: u8) {
        self.host(HostEvent::Mouse { dx, dy, buttons });
    }

    /// The pointer over the picture for a light pen or light gun, as a
    /// fraction of the picture's width and height (`None` off the picture),
    /// so the CRT picture's other size does not matter.
    pub fn pointer(&mut self, pos: Option<(f64, f64)>, buttons: u8) {
        let Some(r) = &self.running else { return };
        let f = r.machine.framebuffer();
        let pos = pos.map(|(fx, fy)| {
            let x = (fx.clamp(0.0, 0.9999) * f64::from(f.width)) as u16;
            let y = (fy.clamp(0.0, 0.9999) * f64::from(f.height)) as u16;
            (x, y)
        });
        self.host(HostEvent::Pointer { pos, buttons });
    }

    pub fn control(&mut self, id: u16, value: u8) {
        if let Some(r) = &mut self.running {
            let at = r.machine.now();
            r.machine.input(TimedInput {
                at,
                target: InputTarget::Panel,
                event: InputEvent::Control {
                    id: ControlId(id),
                    value,
                },
            });
        }
    }

    /// Insert an uploaded file; the game of the cheats it brought, if any.
    pub fn insert(&mut self, slot: u8, path: &str) -> Result<Option<String>, String> {
        let data = self.file(path)?;
        let r = self.running.as_mut().ok_or("no machine running")?;
        insert(r.machine.as_mut(), SlotId(slot), &r.id, path, data.clone())?;
        r.mounted.insert(slot, path.to_string());
        self.cartridge_changed(slot, Some(path));
        self.cheats_for_image(&data)
    }

    pub fn eject(&mut self, slot: u8) -> Result<(), String> {
        let r = self.running.as_mut().ok_or("no machine running")?;
        r.machine
            .media_slot(SlotId(slot))
            .ok_or("no such slot")?
            .eject();
        r.mounted.remove(&slot);
        self.cartridge_changed(slot, None);
        Ok(())
    }

    /// The overlay among the uploaded files for `machine` with the
    /// cartridge `cart` (`None`: the built-in game): a PNG named like the
    /// cartridge (`Scramble.vec` → `scramble.png`) or like the built-in
    /// game (`minestorm.png`), compared as `media_backends::overlays::pick`
    /// does (case, tags and punctuation do not matter).
    fn auto_overlay(
        &self,
        machine: &str,
        cart: Option<&str>,
    ) -> Option<video_crt::overlay::Overlay> {
        let want = match cart {
            Some(c) => c.to_string(),
            None => media_backends::overlays::builtin(machine)?.to_string(),
        };
        let pngs: Vec<(&String, &Vec<u8>)> = self
            .files
            .iter()
            .filter(|(p, _)| p.to_lowercase().ends_with(".png"))
            .collect();
        let i = media_backends::overlays::pick(&want, pngs.iter().map(|(p, _)| p.as_str()))?;
        video_crt::overlay::Overlay::from_png(pngs[i].1).ok()
    }

    /// A slot's medium changed: a cartridge's overlay follows it.
    fn cartridge_changed(&mut self, slot: u8, path: Option<&str>) {
        let Some(r) = self.running.as_ref() else {
            return;
        };
        let is_cart = r
            .machine
            .media_slots()
            .iter()
            .any(|s| s.id == SlotId(slot) && s.kind == MediaKind::Cartridge);
        if !is_cart || r.overlay_fixed {
            return;
        }
        let id = r.id.clone();
        let o = self.auto_overlay(&id, path);
        if let Some(r) = self.running.as_mut() {
            r.overlay = o;
            r.render();
        }
    }

    /// Choose the overlay: an uploaded PNG by its path, `none`, or `auto`
    /// (follow the cartridge; the default).
    pub fn set_overlay(&mut self, path: &str) -> Result<(), String> {
        let r = self.running.as_ref().ok_or("no machine running")?;
        let (o, fixed) = match path {
            "none" => (None, true),
            "auto" => {
                let cart = r
                    .machine
                    .media_slots()
                    .iter()
                    .find(|s| s.kind == MediaKind::Cartridge)
                    .and_then(|s| r.mounted.get(&s.id.0).cloned());
                let id = r.id.clone();
                (self.auto_overlay(&id, cart.as_deref()), false)
            }
            p => (
                Some(
                    video_crt::overlay::Overlay::from_png(&self.file(p)?)
                        .map_err(|e| format!("{p}: {e}"))?,
                ),
                true,
            ),
        };
        let r = self.running.as_mut().ok_or("no machine running")?;
        r.overlay = o;
        r.overlay_fixed = fixed;
        r.render();
        Ok(())
    }

    pub fn reset(&mut self, hard: bool) {
        if let Some(r) = &mut self.running {
            r.machine.reset(if hard {
                ResetKind::Hard
            } else {
                ResetKind::Soft
            });
            r.history.reset();
            r.vectors.reset();
        }
    }

    pub fn save_state(&self) -> Option<Vec<u8>> {
        self.running.as_ref().map(|r| r.machine.save_state())
    }

    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        let r = self.running.as_mut().ok_or("no machine running")?;
        r.machine
            .load_state(data)
            .map_err(|e| format!("savestate rejected: {e:?}"))?;
        r.history.reset();
        r.vectors.reset();
        r.render();
        Ok(())
    }
}

impl Running {
    /// The current picture as RGBA: woven fields, raw or through the CPU
    /// CRT path.
    fn render(&mut self) {
        // A monitor with two tubes (the Logophor 16's) follows the
        // machine's switch between them.
        let output = self.machine.framebuffer().signal.output;
        if let Some(p) = self.crt.as_ref().and_then(|p| p.for_output(output)) {
            self.crt = Some(p);
            self.history = video_crt::Crt::new();
        }
        let m = self.machine.as_ref();
        let frame = m.framebuffer();
        // A vector display through the profile's phosphor: the beam
        // segments with their afterglow, at the picture's size.
        let glow = match (&self.crt, m.vectors()) {
            (Some(p), Some(v))
                if p.phosphor_ms > 0.0 || p.vector_color != video_crt::VectorColor::Phosphor =>
            {
                Some(
                    self.vectors
                        .process(&v, frame.width, frame.height, p.phosphor_ms, p.vector_color)
                        .2
                        .to_vec(),
                )
            }
            _ => None,
        };
        // The overlay in front of the screen, before the CRT stage.
        let glow = match (&self.overlay, glow) {
            (Some(o), glow) => {
                let mut px = glow.unwrap_or_else(|| {
                    (0..frame.height)
                        .flat_map(|y| (0..frame.width).map(move |x| (x, y)))
                        .map(|(x, y)| frame.rgb_at(x, y).unwrap_or_default())
                        .collect()
                });
                o.apply(frame.width, frame.height, &mut px);
                Some(px)
            }
            (None, glow) => glow,
        };
        let frame = match &glow {
            Some(px) => FrameRef {
                pixels: mimic_core::frame::PixelData::Rgb(px),
                luma_chroma: None,
                ..frame
            },
            None => frame,
        };
        self.aspect = video_crt::cpu::pixel_aspect(&frame);
        if let (Some(profile), true) = (&self.crt, self.gpu) {
            // Signal stage here, CRT stage in the page's shader: the
            // picture keeps the source size, `params` sizes the output.
            let woven = self.fields.process(&frame);
            let (w, h) = woven
                .as_ref()
                .map_or((frame.width, frame.height), |(w, h, _)| (*w, *h));
            self.rgba.clear();
            match &woven {
                Some((_, _, px)) => self
                    .rgba
                    .extend(px.iter().flat_map(|c| [c.r, c.g, c.b, 255])),
                None => {
                    for y in 0..h {
                        for x in 0..w {
                            let c = frame.rgb_at(x, y).unwrap_or_default();
                            self.rgba.extend([c.r, c.g, c.b, 255]);
                        }
                    }
                }
            }
            if let Some(decoded) = video_crt::signal::process_rgba(
                w,
                h,
                &self.rgba,
                frame.luma_chroma,
                frame.signal,
                profile,
            ) {
                self.rgba = decoded;
            }
            let sized = mimic_core::FrameRef {
                width: w,
                height: h,
                pixels: mimic_core::frame::PixelData::Rgb(&[]),
                luma_chroma: None,
                signal: frame.signal,
            };
            let out = video_crt::cpu::output_size(&sized, profile, 2);
            self.params = video_crt::gpu::params(profile, (w, h), out, (0, 0));
            self.width = w;
            self.height = h;
            self.aspect = 1.0;
            return;
        }
        if let Some(profile) = &self.crt {
            let img = self.history.render(&frame, profile, 2);
            self.width = img.width;
            self.height = img.height;
            self.aspect = 1.0;
            self.rgba.clear();
            self.rgba.extend(
                img.rgb
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .flat_map(|p| [p[0], p[1], p[2], 255]),
            );
            return;
        }
        let (w, h) = (frame.width, frame.height);
        self.rgba.clear();
        if let Some((fw, fh, px)) = self.fields.process(&frame) {
            self.width = fw;
            self.height = fh;
            self.rgba
                .extend(px.iter().flat_map(|c| [c.r, c.g, c.b, 255]));
            return;
        }
        self.width = w;
        self.height = h;
        self.rgba.reserve(w as usize * h as usize * 4);
        for y in 0..h {
            for x in 0..w {
                let c = frame.rgb_at(x, y).unwrap_or_default();
                self.rgba.extend([c.r, c.g, c.b, 255]);
            }
        }
    }
}

/// The monitor profile for `name`: none for raw pixels ("raw" or empty),
/// the machine's own ("default") or a preset.
fn crt_profile(machine: &str, name: &str) -> Result<Option<video_crt::Profile>, String> {
    Ok(match name {
        "raw" | "" => None,
        "default" => Some(video_crt::Profile::default_for(machine)),
        name => Some(video_crt::Profile::preset(name).ok_or(format!("unknown monitor '{name}'"))?),
    })
}

fn frame_rate(f: &FrameRef<'_>) -> f64 {
    let s = f.signal;
    let per_field = f64::from(s.total_pixels) * f64::from(s.lines_per_field);
    if s.pixel_clock_hz == 0 || per_field == 0.0 {
        return 50.0;
    }
    (f64::from(s.pixel_clock_hz) / per_field).clamp(10.0, 120.0)
}

fn controls_json(m: &dyn Machine) -> Value {
    let list: Vec<Value> = m
        .controls()
        .iter()
        .filter(|c| !c.on_picture)
        .map(|c| {
            let (kind, positions): (&str, &[&str]) = match c.kind {
                mimic_core::ControlKind::Button => ("button", &[]),
                mimic_core::ControlKind::Switch(p) => ("switch", p),
            };
            json!({"id": c.id.0, "name": c.name, "kind": kind, "positions": positions,
                   "value": c.value})
        })
        .collect();
    json!(list)
}

/// The `n`-th slot of `kind`.
fn slot_of(m: &dyn Machine, kind: MediaKind, n: usize) -> Option<SlotId> {
    m.media_slots()
        .into_iter()
        .filter(|s| s.kind == kind)
        .nth(n)
        .map(|s| s.id)
}

fn insert(
    m: &mut dyn Machine,
    slot: SlotId,
    machine_id: &str,
    file: &str,
    data: Vec<u8>,
) -> Result<(), String> {
    let kind = m
        .media_slots()
        .into_iter()
        .find(|s| s.id == slot)
        .ok_or("no such slot")?
        .kind;
    let media = match kind {
        MediaKind::Tape => media_backends::image::tape_from_bytes(file, data, machine_id)
            .map_err(|e| format!("{file}: {e}"))?,
        k => media_backends::image::from_bytes(file, data, k),
    };
    m.media_slot(slot)
        .ok_or("no such slot")?
        .insert(media)
        .map_err(|e| format!("{file}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_webgl_the_picture_stays_at_source_size_and_the_shader_gets_its_params() {
        let mut emu = WebEmu::new();
        emu.set_gpu(true);
        emu.start(&json!({"machine": "c64", "options": {"roms": "stub"}, "crt": "default"}))
            .unwrap();
        emu.run_frame().unwrap();
        let (_, w, h) = emu.frame().unwrap();
        assert_eq!((w, h), (384, 272), "signal stage only: source size");
        let p = emu.crt_params().expect("params for the shader");
        assert_eq!((p[0], p[1]), (384.0, 272.0));
        assert_eq!(p[3], 544.0, "two rows per line");
        assert!(
            p[2] > 600.0 && p[2] < 800.0,
            "width with the pixel aspect: {}",
            p[2]
        );
        assert_eq!(emu.frame_shape(), (1.0, 0.5));
        emu.set_crt("raw").unwrap();
        emu.run_frame().unwrap();
        assert!(emu.crt_params().is_none(), "raw pixels need no shader");
        emu.set_gpu(false);
        emu.set_crt("default").unwrap();
        emu.run_frame().unwrap();
        assert!(emu.crt_params().is_none());
        assert_eq!(
            emu.frame().unwrap().2,
            544,
            "the CPU path renders the output"
        );
    }

    /// A 2 × 1 PNG: left clear, right a red filter.
    fn red_overlay() -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, 2, 1);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header()
            .unwrap()
            .write_image_data(&[0, 0, 0, 0, 255, 0, 0, 255])
            .unwrap();
        out
    }

    #[test]
    fn an_uploaded_picture_named_like_the_game_is_the_overlay() {
        let mut emu = WebEmu::new();
        emu.add_file("MineStorm.png", red_overlay());
        emu.start(&json!({"machine": "vectrex", "options": {"roms": "stub"}}))
            .unwrap();
        for _ in 0..3 {
            emu.run_frame().unwrap();
        }
        let r = emu.running.as_ref().unwrap();
        assert!(r.overlay.is_some(), "the built-in game's overlay");
        // The right half is red: no green there, the room light's red.
        let (px, w, _) = emu.frame().unwrap();
        let right = &px[((w as usize) * 3 / 4) * 4..][..4];
        assert_eq!(right[1], 0);
        assert!(right[0] > 0);
        emu.set_overlay("none").unwrap();
        assert!(emu.running.as_ref().unwrap().overlay.is_none());
        emu.set_overlay("auto").unwrap();
        assert!(emu.running.as_ref().unwrap().overlay.is_some());
        assert!(emu.set_overlay("missing.png").is_err());
    }

    #[test]
    fn the_monitor_switches_while_the_machine_runs() {
        let mut emu = WebEmu::new();
        emu.start(&json!({"machine": "c64", "options": {"roms": "stub"}}))
            .unwrap();
        emu.run_frame().unwrap();
        let (aspect, zoom) = emu.frame_shape();
        assert!((aspect - 0.936).abs() < 0.01, "C64 PAL pixels: {aspect}");
        assert_eq!(zoom, 1.0);
        let raw = emu.frame().map(|(_, w, h)| (w, h)).unwrap();
        emu.set_crt("default").unwrap();
        emu.run_frame().unwrap();
        let crt = emu.frame().map(|(_, w, h)| (w, h)).unwrap();
        assert!(crt.1 >= 2 * raw.1, "two rows a line: {raw:?} -> {crt:?}");
        assert_eq!(emu.frame_shape(), (1.0, 0.5));
        assert!(emu.set_crt("nonsense").is_err());
        emu.set_crt("raw").unwrap();
        emu.run_frame().unwrap();
        assert_eq!(emu.frame().map(|(_, w, h)| (w, h)).unwrap(), raw);
    }

    #[test]
    fn the_slots_tell_which_file_they_hold() {
        let mut emu = WebEmu::new();
        emu.add_file("game.d64", vec![0; 174_848]);
        emu.start(&json!({"machine": "c64", "options": {"roms": "stub"}}))
            .unwrap();
        let disk = |emu: &WebEmu| {
            emu.info()["slots"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["kind"] == "disk")
                .cloned()
                .unwrap()
        };
        let slot = disk(&emu)["id"].as_u64().unwrap() as u8;
        assert!(disk(&emu)["file"].is_null());
        emu.insert(slot, "game.d64").unwrap();
        assert_eq!(disk(&emu)["file"], "game.d64");
        emu.eject(slot).unwrap();
        assert!(disk(&emu)["file"].is_null());
        // Media named at the start are shown too.
        emu.start(&json!({"machine": "c64", "options": {"roms": "stub"},
            "media": [{"file": "game.d64", "kind": "disk"}]}))
            .unwrap();
        assert_eq!(disk(&emu)["file"], "game.d64");
    }

    #[test]
    fn a_machine_runs_with_stub_roms_and_takes_input() {
        let mut emu = WebEmu::new();
        let list = emu.machines();
        assert!(list.as_array().unwrap().iter().any(|m| m["id"] == "c64"));
        let info = emu
            .start(&json!({"machine": "c64", "options": {"roms": "stub"}}))
            .unwrap();
        assert_eq!(info["machine"], "c64");
        assert!(info["slots"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["kind"] == "disk"));
        for _ in 0..3 {
            emu.run_frame().unwrap();
        }
        let (rgba, w, h) = emu.frame().unwrap();
        assert_eq!((w, h), (384, 272));
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        assert!(rgba.chunks(4).all(|p| p[3] == 255));
        let audio = emu.take_audio();
        assert!(audio.len() > 1000, "stereo samples: {}", audio.len());
        assert!(emu.take_audio().is_empty());
        emu.key("KeyA", true);
        emu.key("KeyA", false);
        assert!(emu.button(0, "South", true));
        assert!(!emu.button(0, "Turbo", true));
        let state = emu.save_state().unwrap();
        emu.run_frame().unwrap();
        emu.load_state(&state).unwrap();
        assert!(emu.load_state(&[1, 2, 3]).is_err());
    }

    #[test]
    fn roms_and_media_come_from_uploaded_files() {
        let mut emu = WebEmu::new();
        let err = emu.start(&json!({"machine": "c64"})).unwrap_err();
        assert!(err.contains("kernal"), "{err}");
        // A tape from an uploaded PRG, recorded as the KERNAL saves it.
        emu.add_file("game.prg", vec![0x01, 0x08, 0x60]);
        let info = emu
            .start(&json!({"machine": "c64", "options": {"roms": "stub"},
                           "media": [{"file": "game.prg", "kind": "tape"}]}))
            .unwrap();
        assert_eq!(info["running"], true);
        assert!(emu.insert(9, "game.prg").is_err());
        assert!(emu.insert(0, "nothing.d64").is_err());
        let files = emu.files();
        assert_eq!(files[0]["kind"], "program");
        emu.remove_file("game.prg");
        assert!(emu.files().as_array().unwrap().is_empty());
    }

    #[test]
    fn crt_pictures_and_other_machines() {
        let mut emu = WebEmu::new();
        emu.start(&json!({"machine": "atari2600", "options": {"roms": "stub"}, "crt": "default"}))
            .unwrap();
        emu.run_frame().unwrap();
        let (rgba, w, h) = emu.frame().unwrap();
        assert!(w > 0 && h > 0 && rgba.len() == (w * h * 4) as usize);
        assert!(emu
            .start(&json!({"machine": "c64", "options": {"roms": "stub"}, "crt": "x"}))
            .is_err());
        assert!(emu.start(&json!({"machine": "nothing"})).is_err());
    }

    #[test]
    fn pasted_text_is_typed_several_frames_a_call() {
        let mut emu = WebEmu::new();
        emu.start(&json!({"machine": "c64", "options": {"roms": "stub"}}))
            .unwrap();
        assert_eq!(emu.info()["type"], true);
        assert_eq!(emu.info()["typing"], 0);
        assert_eq!(emu.paste("10 A\r\n20 B\n").unwrap(), 10);
        assert_eq!(emu.paste("RUN").unwrap(), 13);
        let start = emu.running.as_ref().unwrap().machine.now().0;
        emu.run_frame().unwrap();
        let warp = emu.running.as_ref().unwrap().machine.now().0 - start;
        // The stub ROM keeps no keyboard buffer: the keys type the text.
        assert_eq!(
            emu.info()["typing"],
            8,
            "the first line is with the machine"
        );
        let mut calls = 0;
        while emu
            .running
            .as_ref()
            .is_some_and(|r| r.feed.active(r.machine.now()))
        {
            emu.run_frame().unwrap();
            calls += 1;
            assert!(calls < 500, "typing never ends");
        }
        assert_eq!(emu.info()["typing"], 0);
        // Typed: a frame a call again.
        let start = emu.running.as_ref().unwrap().machine.now().0;
        emu.run_frame().unwrap();
        let plain = emu.running.as_ref().unwrap().machine.now().0 - start;
        assert_eq!(warp / plain, PASTE_WARP as u64);

        emu.paste("A\nB\n").unwrap();
        assert_eq!(emu.paste_cancel(), 4);
        assert_eq!(emu.paste_cancel(), 0);

        // A console has no keyboard to type on.
        emu.start(&json!({"machine": "atari2600", "options": {"roms": "stub"}}))
            .unwrap();
        assert_eq!(emu.info()["type"], false);
        assert!(emu.paste("A").is_err());
    }
}
