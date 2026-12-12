//! Contract test for the native debug protocol (JSON lines over TCP),
//! end to end against the sim6502 reference machine. A protocol change that
//! breaks this test needs a version bump in the handshake.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

use mimic_core::registry::MachineConfig;
use mimic_debug::protocol::PROTOCOL_VERSION;
use mimic_debug::{DebugServer, ServerConfig, Session};
use serde_json::{json, Value};

struct Client {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    next_id: u64,
}

impl Client {
    fn connect(server: &DebugServer) -> Self {
        let stream = TcpStream::connect(server.addr()).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        Self {
            reader: BufReader::new(stream.try_clone().unwrap()),
            writer: stream,
            next_id: 1,
        }
    }

    fn recv(&mut self) -> Value {
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line:?}"))
    }

    fn send_raw(&mut self, line: &str) {
        self.writer.write_all(line.as_bytes()).unwrap();
        self.writer.write_all(b"\n").unwrap();
    }

    /// Send a command and return its response, skipping pushed events.
    fn call(&mut self, mut req: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        req["id"] = json!(id);
        self.send_raw(&req.to_string());
        loop {
            let v = self.recv();
            if v.get("event").is_none() {
                assert_eq!(v["id"], id, "responses arrive in order");
                return v;
            }
        }
    }

    fn ok(&mut self, req: Value) -> Value {
        let v = self.call(req);
        assert_eq!(v["ok"], true, "{v}");
        v["result"].clone()
    }
}

impl Client {
    /// Skip events until one named `name` arrives.
    fn event(&mut self, name: &str) -> Value {
        loop {
            let v = self.recv();
            if v["event"] == name {
                return v;
            }
            assert!(v.get("event").is_some(), "unexpected response {v}");
        }
    }
}

fn server() -> DebugServer {
    server_with(MachineConfig::default())
}

/// Subroutines for stepping tests, loaded at $0800:
///
/// ```text
/// 0800 JSR $0810      0810 LDA #$01      0820 INC $0401
/// 0803 JMP $0800      0812 STA $0400     0823 RTS
///                     0815 JSR $0820
///                     0818 RTS
/// ```
fn subroutines() -> MachineConfig {
    let mut mem = vec![0xea; 0x24];
    mem[0x00..0x06].copy_from_slice(&[0x20, 0x10, 0x08, 0x4c, 0x00, 0x08]);
    mem[0x10..0x19].copy_from_slice(&[0xa9, 0x01, 0x8d, 0x00, 0x04, 0x20, 0x20, 0x08, 0x60]);
    mem[0x20..0x24].copy_from_slice(&[0xee, 0x01, 0x04, 0x60]);
    let mut program = vec![0x00, 0x08];
    program.extend_from_slice(&mem);
    let mut config = MachineConfig::default();
    config.roms.insert("program".into(), program);
    config
}

fn server_with(config: MachineConfig) -> DebugServer {
    let machine = mimic_machines::registry()
        .create("sim6502", &config)
        .unwrap();
    DebugServer::start(
        Session::new(machine, "sim6502"),
        ServerConfig {
            vice: None,
            bind: "127.0.0.1:0".parse().unwrap(),
            run: false,
            realtime: false,
        },
    )
    .unwrap()
}

#[test]
fn handshake_and_inspection() {
    let server = server();
    let mut c = Client::connect(&server);
    assert_eq!(
        c.recv(),
        json!({"event": "hello", "protocol": "mimic-debug",
               "version": PROTOCOL_VERSION, "machine": "sim6502"})
    );

    let info = c.ok(json!({"cmd": "info"}));
    assert_eq!(info["devices"], json!(["cpu"]));
    assert_eq!(info["memory_spaces"][0]["addr_bits"], 16);
    assert_eq!(info["running"], false);

    // Reset sequence, then the demo's first instruction.
    let r = c.ok(json!({"cmd": "step_instr"}));
    assert_eq!(r["pc"], 0x0800);
    let r = c.ok(json!({"cmd": "step_instr"}));
    assert_eq!(r["reason"]["kind"], "step_done");
    assert_eq!(r["pc"], 0x0803);

    let regs = c.ok(json!({"cmd": "regs"}));
    let names: Vec<&str> = regs["regs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["PC", "A", "X", "Y", "S", "P"]);

    let d = c.ok(json!({"cmd": "disasm", "addr": 0x0800, "count": 3}));
    let text: Vec<&str> = d["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["text"].as_str().unwrap())
        .collect();
    assert_eq!(text, ["LDA $D010", "STA $D000", "JMP $0800"]);

    let p = c.ok(json!({"cmd": "peek", "addr": 0x0800, "len": 3}));
    assert_eq!(p["bytes"], json!([0xad, 0x10, 0xd0]));

    c.ok(json!({"cmd": "set_reg", "name": "A", "value": 0x42}));
    let regs = c.ok(json!({"cmd": "regs", "device": "cpu"}));
    assert_eq!(regs["regs"][1]["value"], 0x42);

    server.shutdown();
}

#[test]
fn stepping_by_cycle_line_and_frame() {
    let server = server();
    let mut c = Client::connect(&server);
    c.recv();
    let b0 = c.ok(json!({"cmd": "beam"}));
    let r = c.ok(json!({"cmd": "step_cycle"}));
    assert_eq!(r["beam"]["cycle"], b0["cycle"].as_u64().unwrap() + 1);
    let r = c.ok(json!({"cmd": "step_line"}));
    assert_eq!(r["beam"]["line"], 1);
    assert_eq!(r["beam"]["cycle"], 0);
    let r = c.ok(json!({"cmd": "step_frame"}));
    assert_eq!(r["reason"]["kind"], "frame_done");
    assert_eq!(r["beam"]["frame"], 1);
    server.shutdown();
}

#[test]
fn resume_until_breakpoint_pushes_stopped_event() {
    let server = server();
    let mut c = Client::connect(&server);
    c.recv();
    let id = c.ok(json!({"cmd": "break_add", "addr": 0x0806}))["bp"].clone();
    assert_eq!(c.ok(json!({"cmd": "resume"})), json!({"running": true}));
    let ev = c.recv();
    assert_eq!(ev["event"], "resumed");
    assert!(ev["pc"].is_u64(), "{ev}");
    let ev = c.recv();
    assert_eq!(ev["event"], "stopped", "{ev}");
    assert_eq!(
        ev["reason"],
        json!({"kind": "breakpoint", "bp": id, "hits": 1})
    );
    assert_eq!(ev["pc"], 0x0806);
    let info = c.ok(json!({"cmd": "info"}));
    assert_eq!(info["running"], false);

    c.ok(json!({"cmd": "break_remove", "bp": id}));
    c.ok(json!({"cmd": "resume"}));
    let p = c.ok(json!({"cmd": "pause"}));
    assert_eq!(p["reason"]["kind"], "step_done");
    server.shutdown();
}

#[test]
fn errors_do_not_close_the_connection() {
    let server = server();
    let mut c = Client::connect(&server);
    c.recv();
    c.send_raw("this is not json");
    let e = c.recv();
    assert_eq!(e["ok"], false);
    assert!(e["id"].is_null());
    let e = c.call(json!({"cmd": "regs", "device": "z80"}));
    assert_eq!(e["ok"], false);
    assert_eq!(e["error"], "unknown device 'z80'");
    let e = c.call(json!({"cmd": "teleport"}));
    assert_eq!(e["ok"], false);
    c.ok(json!({"cmd": "info"}));
    server.shutdown();
}

#[test]
fn refuses_non_loopback_bind() {
    let machine = mimic_machines::registry()
        .create("sim6502", &MachineConfig::default())
        .unwrap();
    let r = DebugServer::start(
        Session::new(machine, "sim6502"),
        ServerConfig {
            vice: None,
            bind: "0.0.0.0:0".parse().unwrap(),
            run: false,
            realtime: false,
        },
    );
    assert!(r.is_err());
}

#[test]
fn step_over_step_out_and_run_to() {
    let server = server_with(subroutines());
    let mut c = Client::connect(&server);
    c.recv();
    assert_eq!(c.ok(json!({"cmd": "step_instr"}))["pc"], 0x0800, "reset");

    // Over the JSR at $0800: the whole subroutine runs.
    assert_eq!(c.ok(json!({"cmd": "step_over"})), json!({"running": true}));
    let ev = c.event("stopped");
    assert_eq!(ev["reason"]["kind"], "step_done");
    assert_eq!(ev["pc"], 0x0803);
    let p = c.ok(json!({"cmd": "peek", "addr": 0x0400, "len": 2}));
    assert_eq!(p["bytes"], json!([1, 1]), "subroutines ran");

    // Into it, then out of the nested call and the outer one.
    c.ok(json!({"cmd": "step_instr"})); // JMP $0800
    assert_eq!(c.ok(json!({"cmd": "step_instr", "count": 4}))["pc"], 0x0820);
    c.ok(json!({"cmd": "step_out"}));
    assert_eq!(c.event("stopped")["pc"], 0x0818);
    c.ok(json!({"cmd": "step_out"}));
    assert_eq!(c.event("stopped")["pc"], 0x0803);

    c.ok(json!({"cmd": "run_to", "addr": 0x0815}));
    let ev = c.event("stopped");
    assert_eq!(ev["pc"], 0x0815);
    assert_eq!(c.ok(json!({"cmd": "break_list"})), json!([]));

    let d = c.ok(json!({"cmd": "disasm", "addr": 0x0815, "count": 2}));
    assert_eq!(d["lines"][0]["flow"], "call");
    assert_eq!(d["lines"][1]["flow"], "return");
    server.shutdown();
}

#[test]
fn watchpoints_and_conditions() {
    let server = server_with(subroutines());
    let mut c = Client::connect(&server);
    c.recv();
    let w = c.ok(json!({"cmd": "break_add", "kind": "write", "addr": 0x0401}))["bp"].clone();
    c.ok(json!({"cmd": "resume"}));
    let ev = c.event("stopped");
    assert_eq!(
        ev["reason"],
        json!({"kind": "watchpoint", "bp": w, "space": 0, "addr": 0x0401, "write": true, "hits": 1})
    );
    c.ok(json!({"cmd": "break_remove", "bp": w}));

    // Stop at $0812 only once $0401 has reached 3.
    let b = c.ok(json!({
        "cmd": "break_add", "addr": 0x0812, "condition": "[$0401] == 3 && A == 1",
    }))["bp"]
        .clone();
    c.ok(json!({"cmd": "resume"}));
    let ev = c.event("stopped");
    assert_eq!(ev["reason"]["bp"], b);
    assert_eq!(ev["pc"], 0x0812);
    let p = c.ok(json!({"cmd": "peek", "addr": 0x0401, "len": 1}));
    assert_eq!(p["bytes"], json!([3]));

    let e = c.call(json!({"cmd": "break_add", "addr": 1, "condition": "A =="}));
    assert_eq!(e["ok"], false);
    server.shutdown();
}

#[test]
fn poke_savestate_reset_and_chips() {
    let server = server_with(subroutines());
    let mut c = Client::connect(&server);
    c.recv();
    c.ok(json!({"cmd": "poke", "addr": 0x0400, "bytes": [7, 8, 9]}));
    let p = c.ok(json!({"cmd": "peek", "addr": 0x0400, "len": 3}));
    assert_eq!(p["bytes"], json!([7, 8, 9]));

    c.ok(json!({"cmd": "step_instr", "count": 3}));
    let saved = c.ok(json!({"cmd": "save_state"}))["data"].clone();
    let at = c.ok(json!({"cmd": "regs"}));
    c.ok(json!({"cmd": "step_frame"}));
    let r = c.ok(json!({"cmd": "load_state", "data": saved}));
    assert_eq!(r["pc"], at["regs"][0]["value"]);
    assert_eq!(c.ok(json!({"cmd": "regs"})), at);
    let e = c.call(json!({"cmd": "load_state", "data": "AAAA"}));
    assert_eq!(e["ok"], false, "corrupt state is rejected");
    assert_eq!(c.ok(json!({"cmd": "regs"})), at, "and changes nothing");

    let r = c.ok(json!({"cmd": "reset", "kind": "hard"}));
    assert_eq!(r["reason"]["kind"], "step_done");
    assert_eq!(c.ok(json!({"cmd": "step_instr"}))["pc"], 0x0800);
    let p = c.ok(json!({"cmd": "peek", "addr": 0x0400, "len": 1}));
    assert_eq!(p["bytes"], json!([0]), "hard reset restores RAM");

    let chips = c.ok(json!({"cmd": "chips"}));
    assert_eq!(chips[0]["name"], "video");
    assert_eq!(chips[0]["regs"][0]["addr"], 0xd000);
    server.shutdown();
}

#[test]
fn capabilities_subscriptions_and_trace() {
    let server = server();
    let mut c = Client::connect(&server);
    c.recv();
    let caps = c.ok(json!({"cmd": "capabilities"}));
    assert_eq!(caps["version"], PROTOCOL_VERSION);
    for cmd in [
        "step_over",
        "run_to",
        "break_add",
        "save_state",
        "trace_read",
    ] {
        assert!(
            caps["commands"].as_array().unwrap().contains(&json!(cmd)),
            "{cmd}"
        );
    }
    assert!(caps["breakpoint_kinds"]
        .as_array()
        .unwrap()
        .contains(&json!("raster")));

    let e = c.call(json!({"cmd": "subscribe", "events": ["teleported"]}));
    assert_eq!(e["ok"], false);
    c.ok(json!({"cmd": "subscribe", "events": ["frame_ready"]}));
    c.ok(json!({"cmd": "trace_start", "instructions": true, "capacity": 16}));
    c.ok(json!({"cmd": "resume"}));
    let f = c.event("frame_ready");
    assert!(f["beam"]["frame"].as_u64().unwrap() >= 1);
    c.ok(json!({"cmd": "pause"}));
    c.event("stopped");
    let t = c.ok(json!({"cmd": "trace_read"}));
    let entries = t["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 16, "ring buffer keeps the newest");
    assert_eq!(entries[0]["kind"], "instr");
    assert!(t["dropped"].as_u64().unwrap() > 0);
    c.ok(json!({"cmd": "trace_stop"}));
    c.ok(json!({"cmd": "subscribe", "events": []}));
    server.shutdown();
}

#[test]
fn symbols_label_disassembly_and_breakpoints() {
    let server = server_with(subroutines());
    let mut c = Client::connect(&server);
    c.recv();
    let kick = ".label main=$0800\n.namespace sub {\n  .label inner=$0820\n}\n.const N=3\n";
    let r = c.ok(json!({"cmd": "symbols_load", "text": kick}));
    assert_eq!(
        r,
        json!({"format": "kickass", "loaded": 2, "skipped": 0, "total": 2})
    );
    let r = c.ok(json!({"cmd": "symbols_load", "text": "al C:0810 .outer\n", "format": "vice"}));
    assert_eq!(r["total"], 3);

    let d = c.ok(json!({"cmd": "disasm", "addr": 0x0800, "count": 1}));
    assert_eq!(d["lines"][0]["label"], "main");
    assert_eq!(d["lines"][0]["target_label"], "outer", "JSR $0810");

    let bp = c.ok(json!({"cmd": "break_add", "symbol": "sub.inner"}))["bp"].clone();
    assert_eq!(c.ok(json!({"cmd": "break_list"}))[0]["addr"], 0x0820);
    c.ok(json!({"cmd": "resume"}));
    let ev = c.event("stopped");
    assert_eq!(ev["reason"]["bp"], bp);
    assert_eq!(ev["pc"], 0x0820);

    let list = c.ok(json!({"cmd": "symbols_list"}));
    assert_eq!(list[0], json!({"name": "main", "space": 0, "addr": 0x0800}));
    let e = c.call(json!({"cmd": "break_add", "symbol": "nowhere"}));
    assert_eq!(e["ok"], false);
    let e = c.call(json!({"cmd": "symbols_load", "text": "garbage"}));
    assert_eq!(e["ok"], false);
    c.ok(json!({"cmd": "symbols_clear"}));
    assert_eq!(c.ok(json!({"cmd": "symbols_list"})), json!([]));
    server.shutdown();
}

/// Devices from the `mimic-machines` catalogue, images from files: what a
/// frontend lends the session.
struct TestHost;

impl mimic_debug::host::HostServices for TestHost {
    fn device_names(&self, kind: mimic_core::port::PortKind) -> Vec<&'static str> {
        mimic_machines::device_names(kind)
    }

    fn create_device(
        &self,
        name: &str,
        kind: mimic_core::port::PortKind,
    ) -> Option<Box<dyn mimic_core::port::PortDevice>> {
        mimic_machines::create_device(name, kind)
    }

    fn open_media(&self, path: &str) -> Result<mimic_core::media::Media, String> {
        media_backends::image::open(std::path::Path::new(path)).map_err(|e| e.to_string())
    }
}

fn c64_server() -> DebugServer {
    let mut config = MachineConfig::default();
    config.options.insert("roms".into(), "stub".into());
    let machine = mimic_machines::registry().create("c64", &config).unwrap();
    let mut session = Session::new(machine, "c64");
    session.set_host(Box::new(TestHost));
    DebugServer::start(
        session,
        ServerConfig {
            bind: "127.0.0.1:0".parse().unwrap(),
            vice: None,
            run: false,
            realtime: false,
        },
    )
    .unwrap()
}

#[test]
fn ports_devices_and_media() {
    let server = c64_server();
    let mut c = Client::connect(&server);
    c.recv();
    let ports = c.ok(json!({"cmd": "list_ports"}));
    assert_eq!(ports[1]["name"], "control port 2");
    assert_eq!(ports[1]["connected"], true, "default joystick");
    assert_eq!(
        ports[0]["devices"],
        json!(["joystick", "paddles", "mouse1351", "lightpen"])
    );
    c.ok(json!({"cmd": "connect_device", "port": 0, "device": "mouse1351"}));
    assert_eq!(c.event("device_connected")["device"], "mouse1351");
    c.ok(json!({"cmd": "disconnect_device", "port": 0}));
    assert!(c.event("device_connected")["device"].is_null());

    c.ok(json!({"cmd": "connect_device", "port": 0, "device": "joystick"}));
    assert_eq!(c.event("device_connected")["port"], 0);
    let e = c.call(json!({"cmd": "connect_device", "port": 0, "device": "joystick"}));
    assert_eq!(e["ok"], false, "occupied");
    let e = c.call(json!({"cmd": "connect_device", "port": 1, "device": "lightgun"}));
    assert_eq!(e["ok"], false);
    let r = c.ok(json!({"cmd": "disconnect_device", "port": 1}));
    assert_eq!(r["disconnected"], true);
    assert!(c.event("device_connected")["device"].is_null());
    assert_eq!(c.ok(json!({"cmd": "list_ports"}))[1]["connected"], false);

    let slots = c.ok(json!({"cmd": "list_media_slots"}));
    let program = slots
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kind"] == "Program")
        .unwrap()["id"]
        .clone();
    let dir = std::env::temp_dir().join(format!("mimic-media-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let prg = dir.join("t.prg");
    std::fs::write(&prg, [0x00, 0xc0, 0x60]).unwrap();
    let r = c.ok(json!({"cmd": "insert_media", "slot": program, "path": prg.to_str().unwrap()}));
    assert_eq!(r["media"], "t.prg");
    let ev = c.event("media_changed");
    assert_eq!(ev["media"], "t.prg");
    assert_eq!(ev["name"], "program");
    let e = c.call(json!({"cmd": "insert_media", "slot": program, "path": "nope.prg"}));
    assert_eq!(e["ok"], false);
    c.ok(json!({"cmd": "eject_media", "slot": program}));
    assert!(c.event("media_changed")["media"].is_null());
    let e = c.call(json!({"cmd": "set_drive_mode", "slot": program, "mode": "virtual"}));
    assert_eq!(e["ok"], false, "not a drive");
    // Without a DOS ROM drive 8 is the virtual drive; the mode is fixed at
    // start.
    let drive8 = slots
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"].as_str().is_some_and(|n| n.starts_with("drive 8")))
        .expect("virtual drive 8")["id"]
        .clone();
    let r = c.ok(json!({"cmd": "set_drive_mode", "slot": drive8, "mode": "virtual"}));
    assert_eq!(r["mode"], "virtual");
    let e = c.call(json!({"cmd": "set_drive_mode", "slot": drive8, "mode": "true"}));
    assert_eq!(e["ok"], false);
    // The datasette's keys: refused without a tape and by slots without keys.
    let tape = slots
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "tape")
        .expect("tape slot")["id"]
        .clone();
    let e = c.call(json!({"cmd": "media_control", "slot": tape, "command": "play"}));
    assert_eq!(e["ok"], false, "no tape");
    let e = c.call(json!({"cmd": "media_control", "slot": program, "command": "play"}));
    assert_eq!(e["ok"], false, "no keys");
    let tap = dir.join("t.tap");
    let blank = media::tap::Tap::blank(media::tap::TapMachine::C64, media::tap::Video::Pal, 1000);
    std::fs::write(&tap, blank.to_bytes().unwrap()).unwrap();
    c.ok(json!({"cmd": "insert_media", "slot": tape, "path": tap.to_str().unwrap()}));
    for key in ["record", "stop", "rewind", "forward", "play"] {
        let r = c.ok(json!({"cmd": "media_control", "slot": tape, "command": key}));
        assert_eq!(r["command"], key);
    }
    let e = c.call(json!({"cmd": "media_control", "slot": tape, "command": "eject!"}));
    assert_eq!(e["ok"], false);
    let _ = std::fs::remove_dir_all(&dir);
    server.shutdown();
}

#[test]
fn recorded_input_replays_bit_exactly() {
    let server = c64_server();
    let mut c = Client::connect(&server);
    c.recv();
    c.ok(json!({"cmd": "step_frame"}));
    c.ok(json!({"cmd": "record_start"}));
    let r = c.ok(json!({"cmd": "input", "events": [
        {"target": {"port": 1}, "delay": 5000,
         "event": {"type": "joystick", "dirs": ["up", "left"], "buttons": 1}},
        {"target": "keyboard", "delay": 9000, "event": {"type": "key", "key": 7, "down": true}},
    ]}));
    assert_eq!(r["queued"], 2);
    for _ in 0..5 {
        c.ok(json!({"cmd": "step_frame"}));
    }
    let replay = c.ok(json!({"cmd": "record_stop"}));
    assert_eq!(replay["format"], "mimic-replay");
    assert_eq!(replay["events"].as_array().unwrap().len(), 2);
    let recorded_state = c.ok(json!({"cmd": "save_state"}))["data"].clone();

    // Replaying from the start state ends in exactly the same state.
    let r = c.ok(json!({"cmd": "replay_input", "replay": replay}));
    assert_eq!(r["events"], 2);
    for _ in 0..5 {
        c.ok(json!({"cmd": "step_frame"}));
    }
    assert_eq!(c.ok(json!({"cmd": "save_state"}))["data"], recorded_state);

    // Without its events the run differs: the input had an effect.
    let mut silent = replay.clone();
    silent["events"] = json!([]);
    c.ok(json!({"cmd": "replay_input", "replay": silent}));
    for _ in 0..5 {
        c.ok(json!({"cmd": "step_frame"}));
    }
    assert_ne!(c.ok(json!({"cmd": "save_state"}))["data"], recorded_state);

    let e = c.call(json!({"cmd": "record_stop"}));
    assert_eq!(e["ok"], false, "not recording");
    let e = c.call(json!({"cmd": "input", "events": [{"target": "mouse", "event": {}}]}));
    assert_eq!(e["ok"], false);
    server.shutdown();
}

#[test]
fn cheat_search_finds_the_counter_and_a_freeze_pins_it() {
    let server = server_with(subroutines());
    let mut c = Client::connect(&server);
    c.recv();
    // One loop iteration of the program increments $0401 once.
    let iterate = |c: &mut Client| {
        c.ok(json!({"cmd": "run_to", "addr": 0x0812}));
        c.event("stopped");
    };
    iterate(&mut c);
    let r = c.ok(json!({"cmd": "search_start", "size": 1}));
    assert_eq!(r["candidates"], 0x10000);
    let mut left = 0x10000;
    for _ in 0..4 {
        iterate(&mut c);
        left = c.ok(json!({"cmd": "search_next", "op": "increased_by", "value": 1}))["candidates"]
            .as_u64()
            .unwrap();
    }
    assert!((1..10).contains(&left), "{left} candidates");
    let found = c.ok(json!({"cmd": "search_results"}));
    let hit = found["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["addr"] == 0x0401)
        .expect("counter found")
        .clone();
    assert_eq!(hit["value"], hit["last"]);
    let e = c.call(json!({"cmd": "search_next", "op": "eq"}));
    assert_eq!(e["ok"], false, "eq needs a value");
    assert_eq!(
        c.ok(json!({"cmd": "search_results", "max": 1}))["total"],
        left,
        "a bad request keeps the search"
    );

    // Freeze it: the program keeps incrementing, the value stays.
    let f = c.ok(json!({"cmd": "freeze_add", "addr": 0x0401, "value": 7, "label": "Lives"}));
    c.ok(json!({"cmd": "subscribe", "events": ["freeze_blocked_write"]}));
    c.ok(json!({"cmd": "resume"}));
    let ev = c.event("freeze_blocked_write");
    assert_eq!(
        (ev["addr"].clone(), ev["value"].clone()),
        (json!(0x0401), json!(8))
    );
    c.ok(json!({"cmd": "pause"}));
    let p = c.ok(json!({"cmd": "peek", "addr": 0x0400, "len": 3}));
    assert_eq!(p["bytes"][1], 7);
    assert_eq!(p["frozen"], json!([1]), "peek marks frozen bytes");

    let list = c.ok(json!({"cmd": "freeze_list"}));
    assert_eq!(list[0]["label"], "Lives");
    assert_eq!(list[0]["mode"], "block_writes");
    let state = c.ok(json!({"cmd": "save_state"}));

    // Cheat file round trip.
    let saved = c.ok(json!({"cmd": "cheats_save"}));
    let text = saved["text"].as_str().unwrap().to_string();
    assert!(
        text.contains("[[freeze]]") && text.contains("addr = 1025"),
        "{text}"
    );
    c.ok(json!({"cmd": "freeze_remove", "freeze": f["freeze"]}));
    assert_eq!(c.ok(json!({"cmd": "freeze_list"})), json!([]));
    let r = c.ok(json!({"cmd": "cheats_load", "text": text}));
    assert_eq!(r["freezes"].as_array().unwrap().len(), 1);
    let id = c.ok(json!({"cmd": "freeze_list"}))[0]["freeze"].clone();
    assert_eq!(
        c.ok(json!({"cmd": "freeze_toggle", "freeze": id}))["enabled"],
        false
    );
    let e = c.call(json!({"cmd": "cheats_load", "text": "[[freeze]]\nspace = \"nowhere\"\naddr = 1\nvalue = 1\n"}));
    assert_eq!(e["ok"], false);

    // A savestate brings its freezes back.
    c.ok(json!({"cmd": "load_state", "data": state["data"], "freezes": state["freezes"]}));
    let list = c.ok(json!({"cmd": "freeze_list"}));
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["enabled"], true);
    server.shutdown();
}

#[test]
fn console_panel_controls() {
    let mut config = MachineConfig::default();
    config.options.insert("roms".into(), "stub".into());
    let machine = mimic_machines::registry()
        .create("atari2600", &config)
        .unwrap();
    let server = DebugServer::start(
        Session::new(machine, "atari2600"),
        ServerConfig {
            bind: "127.0.0.1:0".parse().unwrap(),
            vice: None,
            run: false,
            realtime: false,
        },
    )
    .unwrap();
    let mut c = Client::connect(&server);
    c.recv();
    let caps = c.ok(json!({"cmd": "capabilities"}));
    for cmd in ["controls", "set_control"] {
        assert!(caps["commands"].as_array().unwrap().contains(&json!(cmd)));
    }
    let controls = c.ok(json!({"cmd": "controls"}));
    assert_eq!(
        controls[0],
        json!({"id": 0, "name": "POWER", "kind": "button", "positions": [], "value": 0})
    );
    assert_eq!(
        controls[3],
        json!({"id": 3, "name": "TV TYPE", "kind": "switch", "positions": ["COLOR", "B/W"], "value": 0})
    );
    // A switch moves once the machine runs a cycle; SWCHB D3 follows it.
    c.ok(json!({"cmd": "set_control", "control": 3, "value": 1}));
    c.ok(json!({"cmd": "step_cycle"}));
    assert_eq!(c.ok(json!({"cmd": "controls"}))[3]["value"], 1);
    let swchb = c.ok(json!({"cmd": "peek", "addr": 0x282, "len": 1}));
    assert_eq!(
        swchb["bytes"][0].as_u64().unwrap() & 0x08,
        0,
        "black and white"
    );
    // Through the generic input command too.
    c.ok(json!({"cmd": "input", "events": [{"target": "panel", "event": {"type": "control", "id": 1, "value": 1}}]}));
    c.ok(json!({"cmd": "step_cycle"}));
    assert_eq!(
        c.ok(json!({"cmd": "controls"}))[1]["value"],
        1,
        "RESET held"
    );
    for bad in [
        json!({"cmd": "set_control", "control": 99, "value": 0}),
        json!({"cmd": "set_control", "control": 3, "value": 2}),
    ] {
        assert_eq!(c.call(bad)["ok"], false);
    }
    server.shutdown();
}

#[test]
fn graphics_data_views() {
    let server = c64_server();
    let mut c = Client::connect(&server);
    c.recv();
    let caps = c.ok(json!({"cmd": "capabilities"}));
    for cmd in ["gfx_list", "gfx_get"] {
        assert!(caps["commands"].as_array().unwrap().contains(&json!(cmd)));
    }
    let views = c.ok(json!({"cmd": "gfx_list"}));
    let ids: Vec<&str> = views
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["sprites", "charset", "bitmap", "screen", "palette"]);
    assert_eq!(views[0]["kind"], "sprites");
    assert_eq!(views[0]["name"], "VIC-II sprites");
    assert!(views[0]["options"]
        .as_array()
        .unwrap()
        .iter()
        .any(|o| o["name"] == "index"));
    // Screen memory: put a byte there and see it in the raw data.
    c.ok(json!({"cmd": "step_frame"}));
    let screen = c.ok(json!({"cmd": "gfx_get", "view": "screen"}));
    let base = screen["addr"].as_u64().unwrap();
    c.ok(json!({"cmd": "poke", "addr": base, "bytes": [0x42]}));
    let screen = c.ok(json!({"cmd": "gfx_get", "view": "screen", "scale": 2}));
    assert_eq!(
        (screen["width"].as_u64(), screen["height"].as_u64()),
        (Some(320), Some(200))
    );
    assert_eq!(screen["format"], "png");
    let raw = mimic_debug::protocol::base64_decode(screen["raw"].as_str().unwrap()).unwrap();
    assert_eq!((raw.len(), raw[0]), (1000, 0x42));
    let png = mimic_debug::protocol::base64_decode(screen["image"].as_str().unwrap()).unwrap();
    assert_eq!(&png[1..4], b"PNG");
    // Indexed pixels with the palette; options select one sprite.
    let s = c.ok(
        json!({"cmd": "gfx_get", "view": "sprites", "format": "indexed",
                        "options": {"index": 2}}),
    );
    assert_eq!(
        (s["width"].as_u64(), s["height"].as_u64()),
        (Some(24), Some(21))
    );
    let px = mimic_debug::protocol::base64_decode(s["pixels"].as_str().unwrap()).unwrap();
    assert_eq!(px.len(), 24 * 21);
    assert_eq!(s["palette"].as_array().unwrap().len(), 17);
    assert!(s["params"]["ptr2"].is_u64());
    let q = c.ok(json!({"cmd": "gfx_get", "view": "palette", "format": "qoi"}));
    let qoi = mimic_debug::protocol::base64_decode(q["image"].as_str().unwrap()).unwrap();
    assert_eq!(&qoi[..4], b"qoif");
    for bad in [
        json!({"cmd": "gfx_get", "view": "nothing"}),
        json!({"cmd": "gfx_get", "view": "screen", "format": "gif"}),
    ] {
        assert_eq!(c.call(bad)["ok"], false);
    }
    server.shutdown();
}

#[test]
fn rewind_and_step_back() {
    let server = server_with(subroutines());
    let mut c = Client::connect(&server);
    c.recv();
    // Step back by instructions: the PCs come back in reverse.
    let mut pcs = vec![c.ok(json!({"cmd": "step_instr"}))["pc"].clone()];
    for _ in 0..6 {
        pcs.push(c.ok(json!({"cmd": "step_instr"}))["pc"].clone());
    }
    let regs_before = c.ok(json!({"cmd": "regs"}));
    let r = c.ok(json!({"cmd": "step_back"}));
    assert_eq!(r["pc"], pcs[5]);
    let r = c.ok(json!({"cmd": "step_back", "count": 3}));
    assert_eq!(r["pc"], pcs[2]);
    // Forward again: the same path, the same registers.
    c.ok(json!({"cmd": "step_instr", "count": 4}));
    assert_eq!(c.ok(json!({"cmd": "regs"})), regs_before);
    // A poke is not in any earlier state: no stepping back across it.
    c.ok(json!({"cmd": "poke", "addr": 0x0400, "bytes": [5]}));
    assert_eq!(c.call(json!({"cmd": "step_back"}))["ok"], false);
    c.ok(json!({"cmd": "step_instr"}));
    c.ok(json!({"cmd": "step_back"}));
    let p = c.ok(json!({"cmd": "peek", "addr": 0x0400, "len": 1}));
    assert_eq!(p["bytes"], json!([5]), "the poke stays");

    // The ring: states while running, back by frames.
    assert_eq!(c.ok(json!({"cmd": "rewind_info"}))["enabled"], false);
    assert_eq!(c.call(json!({"cmd": "rewind"}))["ok"], false);
    let info = c.ok(json!({"cmd": "rewind_config", "frames": 1, "budget_mb": 8}));
    assert_eq!(
        (info["enabled"].clone(), info["interval"].clone()),
        (json!(true), json!(1))
    );
    c.ok(json!({"cmd": "resume"}));
    std::thread::sleep(Duration::from_millis(300));
    c.ok(json!({"cmd": "pause"}));
    let info = c.ok(json!({"cmd": "rewind_info"}));
    let entries = info["entries"].as_u64().unwrap();
    assert!(entries >= 3, "{info}");
    assert!(info["bytes"].as_u64().unwrap() <= 8 << 20);
    let newest = info["newest"]["frame"].as_u64().unwrap();
    // Two states back from now (the newest one counts if it is older than now).
    let r = c.ok(json!({"cmd": "rewind", "count": 2}));
    let frame = r["frame"].as_u64().unwrap();
    assert!(
        frame == newest - 1 || frame == newest - 2,
        "{r} newest {newest}"
    );
    assert_eq!(
        c.ok(json!({"cmd": "rewind_info"}))["entries"].as_u64(),
        Some(entries - (newest - frame)),
        "newer states dropped"
    );
    // Stepping back works from a rewound state too; a state from the end
    // of a frame may lie inside an instruction, so the first boundary is
    // the first one back to reach.
    c.ok(json!({"cmd": "step_instr"}));
    let at = c.ok(json!({"cmd": "regs"}));
    c.ok(json!({"cmd": "step_instr", "count": 2}));
    c.ok(json!({"cmd": "step_back", "count": 2}));
    assert_eq!(c.ok(json!({"cmd": "regs"})), at);
    assert_eq!(c.call(json!({"cmd": "step_back"}))["ok"], false);
    let off = c.ok(json!({"cmd": "rewind_config", "frames": 0}));
    assert_eq!(off["enabled"], false);
    server.shutdown();
}

#[test]
fn overlays_frames_and_the_stopped_frame_event() {
    let server = server_with(subroutines());
    let mut c = Client::connect(&server);
    c.recv();
    let list = c.ok(json!({"cmd": "overlay_list"}));
    let ids: Vec<&str> = list["overlays"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["id"].as_str().unwrap())
        .collect();
    assert_eq!(&ids[..2], ["beam", "grid"]);
    assert_eq!(
        c.call(json!({"cmd": "overlay_set", "overlays": ["nope"]}))["ok"],
        false
    );
    let set = c.ok(json!({"cmd": "overlay_set", "overlays": ["beam", "grid"]}));
    assert_eq!(set["active"], json!(["beam", "grid"]));
    // Stop mid-frame: the partial picture with the beam marked.
    c.ok(json!({"cmd": "step_frame"}));
    c.ok(json!({"cmd": "step_line"}));
    for _ in 0..50 {
        c.ok(json!({"cmd": "step_line"}));
    }
    let beam = c.ok(json!({"cmd": "overlay_get", "overlay": "beam"}));
    assert_eq!(beam["beam"]["row"], 51);
    let grid = c.ok(json!({"cmd": "overlay_get", "overlay": "grid"}));
    assert_eq!(grid["grid"][1], json!({"row": 8, "line": 8}));
    let plain = c.ok(json!({"cmd": "frame"}));
    assert_eq!(
        (plain["width"].as_u64(), plain["partial"].clone()),
        (Some(384), json!(true))
    );
    let marked = c.ok(json!({"cmd": "frame", "overlays": ["beam"], "scale": 2}));
    assert_eq!(marked["width"].as_u64(), Some(768));
    assert_ne!(
        plain["image"],
        c.ok(json!({"cmd": "frame", "overlays": ["beam"]}))["image"]
    );
    // stopped_frame follows stopped for subscribers.
    c.ok(json!({"cmd": "subscribe", "events": ["stopped_frame"]}));
    c.ok(json!({"cmd": "break_add", "addr": 0x0820}));
    c.ok(json!({"cmd": "resume"}));
    c.event("stopped");
    let ev = c.event("stopped_frame");
    let png = mimic_debug::protocol::base64_decode(ev["image"].as_str().unwrap()).unwrap();
    assert_eq!(&png[1..4], b"PNG");
    assert_eq!(ev["partial"], true);
    server.shutdown();
}

/// Protocol 10: a vector display's beam segments (`vectors`), announced in
/// `capabilities`; machines without one answer with an error.
#[test]
fn vector_display_segments() {
    let mut config = MachineConfig::default();
    config.options.insert("roms".into(), "stub".into());
    let machine = mimic_machines::registry()
        .create("vectrex", &config)
        .unwrap();
    let server = DebugServer::start(
        Session::new(machine, "vectrex"),
        ServerConfig {
            bind: "127.0.0.1:0".parse().unwrap(),
            vice: None,
            run: false,
            realtime: false,
        },
    )
    .unwrap();
    let mut c = Client::connect(&server);
    c.recv();
    let caps = c.ok(json!({"cmd": "capabilities"}));
    assert_eq!(caps["vectors"], true);
    assert!(caps["commands"]
        .as_array()
        .unwrap()
        .contains(&json!("vectors")));
    for _ in 0..3 {
        c.ok(json!({"cmd": "step_frame"}));
    }
    let v = c.ok(json!({"cmd": "vectors"}));
    assert_eq!(v["frame_cycles"], 30_000);
    assert_eq!(v["cycle_hz"], 1_500_000);
    let segs = v["segments"].as_array().unwrap();
    assert_eq!(v["count"], segs.len());
    assert!(!segs.is_empty());
    // [x0, y0, x1, y1, intensity, r, g, b, cycles, at], in drawing order.
    let s = segs[0].as_array().unwrap();
    assert_eq!(s.len(), 10);
    let ats: Vec<u64> = segs.iter().map(|s| s[9].as_u64().unwrap()).collect();
    assert!(ats.windows(2).all(|w| w[0] <= w[1]), "{ats:?}");
    // A raster machine has none.
    let other = server_with(MachineConfig::default());
    let mut c = Client::connect(&other);
    c.recv();
    assert_eq!(c.ok(json!({"cmd": "capabilities"}))["vectors"], false);
    let e = c.call(json!({"cmd": "vectors"}));
    assert_eq!(e["ok"], false);
}

/// Protocol 11: the BASIC debugger (`basic_*`), announced in
/// `capabilities`, against the toy BASIC machine of `mimic-core` (no ROM
/// needed); machines without a BASIC answer with an error.
///
/// ```text
/// 10 A=5:GOSUB 100:A=A-2
/// 20 FOR I=1 TO 2:B=B+10:NEXT
/// 30 GOTO 10
/// 100 A=A+1:RETURN
/// ```
#[test]
fn basic_debugger() {
    use mimic_core::testing::basic::{ToyBasic, ToyStmt::*};
    let machine = ToyBasic::new(&[
        (10, &[Let('A', 5), Gosub(100), Add('A', -2)]),
        (20, &[For('I', 1, 2), Add('B', 10), Next]),
        (30, &[Goto(10)]),
        (100, &[Add('A', 1), Return]),
    ]);
    let server = DebugServer::start(
        Session::new(Box::new(machine), "toybasic"),
        ServerConfig {
            bind: "127.0.0.1:0".parse().unwrap(),
            vice: None,
            run: false,
            realtime: false,
        },
    )
    .unwrap();
    let mut c = Client::connect(&server);
    assert_eq!(c.recv()["version"], PROTOCOL_VERSION);
    let caps = c.ok(json!({"cmd": "capabilities"}));
    assert_eq!(caps["basic"], true);
    for cmd in [
        "basic_info",
        "basic_state",
        "basic_list",
        "basic_vars",
        "basic_array",
        "basic_set_var",
        "basic_stack",
        "basic_break_add",
        "basic_break_remove",
        "basic_break_enable",
        "basic_break_condition",
        "basic_break_list",
        "basic_step",
        "basic_run_to",
    ] {
        assert!(caps["commands"].as_array().unwrap().contains(&json!(cmd)));
    }
    assert_eq!(
        c.ok(json!({"cmd": "basic_info"})),
        json!({"dialect": "Toy BASIC", "granularity": "statement", "space": 0, "name_len": 0})
    );
    assert_eq!(
        c.ok(json!({"cmd": "basic_state"})),
        json!({"mode": "running", "line": 10, "statement": 0, "addr": 0x1003, "depth": 0})
    );
    let list = c.ok(json!({"cmd": "basic_list", "from": 20, "to": 30}));
    assert_eq!(
        list["current"],
        json!({"mode": "running", "line": 10, "statement": 0})
    );
    let line = &list["lines"][0];
    assert_eq!(
        (
            line["line"].clone(),
            line["addr"].clone(),
            line["text"].clone()
        ),
        (json!(20), json!(0x100e), json!("FOR I=1 TO 2:B=B+10:NEXT"))
    );
    assert_eq!(line["statements"], json!([0, 13, 20]));
    let raw = mimic_debug::protocol::base64_decode(line["raw"].as_str().unwrap()).unwrap();
    assert_eq!(raw[..3], [14, 20, 0]);
    assert_eq!(list["lines"].as_array().unwrap().len(), 2);

    // A breakpoint on a line: `stopped` carries line and statement.
    let bp = c.ok(json!({"cmd": "basic_break_add", "line": 100}))["bp"].clone();
    assert_eq!(c.ok(json!({"cmd": "resume"})), json!({"running": true}));
    let ev = c.event("stopped");
    assert_eq!(
        ev["reason"],
        json!({"kind": "basic_break", "bp": bp, "hits": 1, "mode": "running",
               "line": 100, "statement": 0})
    );
    assert_eq!(
        c.ok(json!({"cmd": "basic_stack"})),
        json!({"depth": 1, "frames": [{"kind": "gosub", "line": 10, "statement": 1}]})
    );
    assert_eq!(
        c.ok(json!({"cmd": "basic_break_list"})),
        json!([{"bp": bp, "line": 100, "statement": null, "enabled": true, "hits": 1,
                "condition": null, "ignore": 0}])
    );
    c.ok(json!({"cmd": "basic_break_enable", "bp": bp, "enabled": false}));
    // Protocol 12: a condition and an ignore count, replaced and listed.
    c.ok(json!({"cmd": "basic_break_condition", "bp": bp, "condition": "A > 5"}));
    assert_eq!(
        c.ok(json!({"cmd": "basic_break_list"}))[0]["condition"],
        "A > 5"
    );
    c.ok(json!({"cmd": "basic_break_condition", "bp": bp}));
    c.ok(json!({"cmd": "basic_break_remove", "bp": bp}));
    let with = c.ok(
        json!({"cmd": "basic_break_add", "line": 100, "enabled": false,
                           "condition": "A = 5", "ignore": 2}),
    )["bp"]
        .clone();
    assert_eq!(
        c.ok(json!({"cmd": "basic_break_list"})),
        json!([{"bp": with, "line": 100, "statement": null, "enabled": false, "hits": 0,
                "condition": "A = 5", "ignore": 2}])
    );
    let bad = c.call(json!({"cmd": "basic_break_add", "line": 100, "condition": "A ="}));
    assert_eq!(bad["ok"], false);
    c.ok(json!({"cmd": "basic_break_remove", "bp": with}));

    // Variables: read, write, see the program use the new value.
    let vars = c.ok(json!({"cmd": "basic_vars"}));
    assert_eq!(
        vars["vars"][0],
        json!({"name": "A", "type": "int", "addr": 0x0200, "value": 5})
    );
    c.ok(json!({"cmd": "basic_set_var", "name": "A", "value": 50}));
    c.ok(json!({"cmd": "basic_set_var", "name": "S$", "value": "MIMIC"}));
    c.ok(json!({"cmd": "basic_set_var", "name": "@", "index": 1, "value": 7}));
    assert_eq!(
        c.ok(json!({"cmd": "basic_array", "name": "@", "count": 3})),
        json!({"name": "@", "first": 0, "values": [0, 7, 0]})
    );

    // Steps are asynchronous and end with `stopped`.
    let step = |c: &mut Client, kind: &str| {
        assert_eq!(
            c.ok(json!({"cmd": "basic_step", "kind": kind})),
            json!({"running": true})
        );
        let r = c.event("stopped")["reason"].clone();
        assert_eq!(
            (r["kind"].clone(), r["step"].clone()),
            (json!("basic_step"), json!(kind))
        );
        (
            r["line"].as_u64().unwrap(),
            r["statement"].as_u64().unwrap(),
        )
    };
    assert_eq!(step(&mut c, "statement"), (100, 1));
    assert_eq!(step(&mut c, "out"), (10, 2));
    assert_eq!(step(&mut c, "line"), (20, 0));
    let vars = c.ok(json!({"cmd": "basic_vars"}));
    assert_eq!(vars["vars"][0]["value"], 49);
    assert!(vars["vars"]
        .as_array()
        .unwrap()
        .contains(&json!({"name": "S$", "type": "string", "addr": 0x0260, "value": "MIMIC"})));
    assert_eq!(step(&mut c, "statement"), (20, 1));
    let stack = c.ok(json!({"cmd": "basic_stack"}));
    assert_eq!(
        stack["frames"],
        json!([{"kind": "for", "var": "I", "limit": 2, "step": 1, "line": 20, "statement": 0}])
    );
    assert_eq!(step(&mut c, "over"), (30, 0));
    assert_eq!(
        c.ok(json!({"cmd": "basic_run_to", "line": 20, "statement": 2}))["running"],
        true
    );
    let r = c.event("stopped")["reason"].clone();
    assert_eq!(
        r,
        json!({"kind": "basic_step", "step": "run_to", "mode": "running",
               "line": 20, "statement": 2})
    );
    // The machine-level debugger still works beside it.
    let r = c.ok(json!({"cmd": "step_instr"}));
    assert_eq!(r["reason"]["kind"], "step_done");
    for bad in [
        json!({"cmd": "basic_step", "kind": "out"}),
        json!({"cmd": "basic_step", "kind": "sideways"}),
        json!({"cmd": "basic_break_remove", "bp": 99}),
        json!({"cmd": "basic_set_var", "name": "A", "value": "text"}),
        json!({"cmd": "basic_set_var", "name": "A", "value": 1e9}),
        json!({"cmd": "basic_array", "name": "A"}),
    ] {
        assert_eq!(c.call(bad)["ok"], false);
    }
    server.shutdown();

    // A machine without a BASIC the debugger can follow.
    let other = server_with(MachineConfig::default());
    let mut c = Client::connect(&other);
    c.recv();
    assert_eq!(c.ok(json!({"cmd": "capabilities"}))["basic"], false);
    for cmd in ["basic_info", "basic_list", "basic_step"] {
        assert_eq!(c.call(json!({"cmd": cmd}))["ok"], false);
    }
    other.shutdown();
}

/// Protocol 13: text typed on the machine's keyboard.
#[test]
fn typed_text() {
    use mimic_core::testing::basic::{ToyBasic, KEYS};
    let server = DebugServer::start(
        Session::new(Box::new(ToyBasic::new(&[])), "toybasic"),
        ServerConfig {
            bind: "127.0.0.1:0".parse().unwrap(),
            vice: None,
            run: false,
            realtime: false,
        },
    )
    .unwrap();
    let mut c = Client::connect(&server);
    assert_eq!(c.recv()["version"], 14);
    let caps = c.ok(json!({"cmd": "capabilities"}));
    assert_eq!(caps["type"], true);
    for cmd in ["type", "type_cancel"] {
        assert!(
            caps["commands"].as_array().unwrap().contains(&json!(cmd)),
            "{cmd}"
        );
    }

    // Paused, the text waits; line ends of every kind are one RETURN.
    assert_eq!(
        c.ok(json!({"cmd": "type", "text": "10 A\r\n20 B\n"})),
        json!({"queued": 10, "pending": 10, "active": true})
    );
    assert_eq!(c.ok(json!({"cmd": "type", "text": "RUN"}))["pending"], 13);
    c.ok(json!({"cmd": "resume"}));
    let mut polls = 0;
    while c.ok(json!({"cmd": "type"}))["active"] == true {
        std::thread::sleep(std::time::Duration::from_millis(5));
        polls += 1;
        assert!(polls < 2000, "typing never ends");
    }
    c.ok(json!({"cmd": "pause"}));
    let p = c.ok(json!({"cmd": "peek", "addr": KEYS, "len": 14}));
    let keys: Vec<u8> = p["bytes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b.as_u64().unwrap() as u8)
        .collect();
    assert_eq!(keys[0], 13);
    assert_eq!(&keys[1..], b"10 A\n20 B\nRUN");

    // Dropping what waits; text needs a machine with a keyboard to type on.
    c.ok(json!({"cmd": "type", "text": "X\nY\n"}));
    assert_eq!(c.ok(json!({"cmd": "type_cancel"})), json!({"dropped": 4}));
    assert_eq!(c.ok(json!({"cmd": "type"}))["pending"], 0);
    let bad = c.call(json!({"cmd": "type", "text": 5}));
    assert_eq!(bad["ok"], false);
}

/// A frontend that records: it keeps what `capture_start` asked for.
#[derive(Default)]
struct CaptureHost {
    running: std::sync::Mutex<Option<mimic_debug::host::CaptureInfo>>,
}

impl mimic_debug::host::HostServices for CaptureHost {
    fn device_names(&self, _kind: mimic_core::port::PortKind) -> Vec<&'static str> {
        Vec::new()
    }

    fn create_device(
        &self,
        _name: &str,
        _kind: mimic_core::port::PortKind,
    ) -> Option<Box<dyn mimic_core::port::PortDevice>> {
        None
    }

    fn open_media(&self, path: &str) -> Result<mimic_core::media::Media, String> {
        Err(format!("{path}: no media here"))
    }

    fn capture_start(
        &self,
        request: &mimic_debug::host::CaptureRequest,
        frame: &mimic_core::FrameRef<'_>,
    ) -> Result<mimic_debug::host::CaptureInfo, String> {
        assert!(frame.width > 0, "the machine's picture comes along");
        let mut running = self.running.lock().unwrap();
        if running.is_some() {
            return Err("a recording is already running".into());
        }
        let info = mimic_debug::host::CaptureInfo {
            active: true,
            path: request.path.clone().unwrap_or_else(|| "c64-001.mp4".into()),
            tracks: request.tracks.clone().unwrap_or_else(|| "av".into()),
            frames: 0,
            seconds: 0.0,
        };
        *running = Some(info.clone());
        Ok(info)
    }

    fn capture_stop(&self) -> Result<mimic_debug::host::CaptureInfo, String> {
        let mut info = self
            .running
            .lock()
            .unwrap()
            .take()
            .ok_or("no recording is running")?;
        info.active = false;
        info.frames = 50;
        info.seconds = 1.0;
        Ok(info)
    }

    fn capture_status(&self) -> Option<mimic_debug::host::CaptureInfo> {
        self.running.lock().unwrap().clone()
    }
}

/// Protocol 14: video capture by the frontend.
#[test]
fn capture_commands_reach_the_frontend() {
    let mut config = MachineConfig::default();
    config.options.insert("roms".into(), "stub".into());
    let start = |host: Box<dyn mimic_debug::host::HostServices>| {
        let mut session = Session::new(
            mimic_machines::registry().create("c64", &config).unwrap(),
            "c64",
        );
        session.set_host(host);
        DebugServer::start(
            session,
            ServerConfig {
                bind: "127.0.0.1:0".parse().unwrap(),
                vice: None,
                run: false,
                realtime: false,
            },
        )
        .unwrap()
    };

    let server = start(Box::<CaptureHost>::default());
    let mut c = Client::connect(&server);
    assert_eq!(c.recv()["version"], 14);
    let caps = c.ok(json!({"cmd": "capabilities"}));
    for cmd in ["capture_start", "capture_stop", "capture_status"] {
        assert!(
            caps["commands"].as_array().unwrap().contains(&json!(cmd)),
            "{cmd}"
        );
    }
    assert_eq!(
        c.ok(json!({"cmd": "capture_status"})),
        json!({"active": false})
    );
    // Everything is optional; the frontend names the file.
    let r = c.ok(json!({"cmd": "capture_start"}));
    assert_eq!(
        r,
        json!({"active": true, "path": "c64-001.mp4", "tracks": "av", "frames": 0, "seconds": 0.0})
    );
    assert_eq!(c.ok(json!({"cmd": "capture_status"}))["active"], true);
    let again = c.call(json!({"cmd": "capture_start"}));
    assert_eq!(again["ok"], false);
    let r = c.ok(json!({"cmd": "capture_stop"}));
    assert_eq!(r["active"], false);
    assert_eq!(r["frames"], 50);
    assert_eq!(r["seconds"], 1.0);
    // What the client asks for arrives.
    let r = c.ok(json!({
        "cmd": "capture_start", "path": "clip.mkv", "tracks": "audio", "scale": 3
    }));
    assert_eq!(r["path"], "clip.mkv");
    assert_eq!(r["tracks"], "audio");
    c.ok(json!({"cmd": "capture_stop"}));
    let none = c.call(json!({"cmd": "capture_stop"}));
    assert_eq!(none["ok"], false);
    let bad = c.call(json!({"cmd": "capture_start", "scale": "big"}));
    assert_eq!(bad["ok"], false);

    // A frontend without a recorder says so.
    let server = start(Box::new(TestHost));
    let mut c = Client::connect(&server);
    c.recv();
    let r = c.call(json!({"cmd": "capture_start"}));
    assert_eq!(r["ok"], false);
    assert!(
        r["error"].as_str().unwrap().contains("cannot record"),
        "{r}"
    );
    assert_eq!(
        c.ok(json!({"cmd": "capture_status"})),
        json!({"active": false})
    );
}
