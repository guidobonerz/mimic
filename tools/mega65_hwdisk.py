"""The MEGA65 hardware disk: a D81 whose program measures a MEGA65 and saves
the values onto the disk itself, to be compared with mimic's.

1. `build OUT.d81` makes the disk. Copy it onto the MEGA65's SD card (or
   write it to a real 3.5-inch disk), mount it as drive 8 and type
       RUN "MEASURE"
   (or DLOAD "MEASURE" and RUN). It takes about 20 seconds, the screen is
   blank for part of them; then it shows the sprite edges and "SAVED".
2. Take the D81 back and run `results IN.d81`, with `--against OTHER.d81`
   side by side with another run. mimic's own comes from the test
   `hardware_disk_measures_and_saves` in tests/tests/mega65_boot.rs
   (EMU_M65_HWDISK=OUT.d81; saved as target/tmp/mega65-hwdisk.d81).

What is measured (no photographs needed):
- the VIC-IV's registers as BASIC 65 leaves them ($D000-$D07F): the border
  and text positions this project had to assume, and the board's id;
- where sprites are: a sprite is moved over the only character on the
  screen, and the sprite-data collision register ($D01F) tells at which
  positions they touch; X and Y, as on the VIC-II and with H640/V400;
- the time of instructions at 40, 3.5 and 1 MHz, by CIA 2's timers: 8192
  of each, with the time of the empty loop taken off;
- a hypervisor trap, DMA fills and copies, the length of a frame;
- single questions: division by zero, writes to FRAMECOUNT, N/Z/V after
  decimal additions.

The program changes nothing but registers it puts back, 64 KB from $40000
(BASIC's graphics memory) and the file RESULTS on the disk. BASIC's clock TI
is wrong afterwards (it uses the same timers).

usage: python tools/mega65_hwdisk.py build OUT.d81
       python tools/mega65_hwdisk.py results IN.d81 [--against OTHER.d81]
"""
import struct
import sys

BASIC = 0x2001
CODE = 0x2400
SCRATCH = 0x6E00   # data the measured instructions work on
RES = 0x7000       # the results, saved up to END
R_REGS, R_ID, R_MISC, R_SWEEP, R_TIME, R_END = 0x10, 0x90, 0xA0, 0x100, 0x300, 0xC00
MAGIC = b"MIMICM65"
VERSION = 1
LOOPS = 256
SPEEDS = ("40 MHz", "3.5 MHz", "1 MHz")

# (name, bytes of one copy, copies in the loop)
S = SCRATCH
LO, HI = S & 0xFF, S >> 8


def absolute(op, addr=S):
    return bytes([op, addr & 0xFF, addr >> 8])


TESTS = [
    ("empty loop", b"", 0),
    ("CLV", b"\xb8", 32),
    ("INX", b"\xe8", 32),
    ("TAX", b"\xaa", 32),
    ("INC A", b"\x1a", 32),
    ("NEG A", b"\x42\xb8", 32),                # NEG and CLV: 42 42 is a prefix
    ("ASL A", b"\x0a", 32),
    ("LDA #", b"\xa9\x01", 32),
    ("ADC #", b"\x69\x01", 32),
    ("LDA zp", b"\xa5\xfb", 32),
    ("LDA abs", absolute(0xAD), 32),
    ("LDA abs,X", absolute(0xBD), 32),
    ("LDA abs,X page", absolute(0xBD, S + 0xFF), 32),   # X = 1
    ("LDA (zp),Y", b"\xb1\xfb", 32),
    ("LDA (zp),Z", b"\xb2\xfb", 32),
    ("LDA [zp],Z", b"\xea\xb2\xfb", 32),
    ("STA zp", b"\x85\xfa", 32),
    ("STA abs", absolute(0x8D), 32),
    ("STA abs,X", absolute(0x9D), 32),
    ("STA (zp),Y", b"\x91\xfb", 32),
    ("STA (zp),Z", b"\x92\xfb", 32),
    ("STA [zp],Z", b"\xea\x92\xfb", 32),
    ("INC zp", b"\xe6\xfa", 32),
    ("INC abs", absolute(0xEE), 32),
    ("ASL abs", absolute(0x0E), 32),
    ("INW zp", b"\xe3\xf9", 32),
    ("ASW abs", absolute(0xCB), 32),
    ("ADC abs", absolute(0x6D), 32),
    ("BRA", b"\x80\x00", 32),
    ("BCC taken", b"\x90\x00", 32),
    ("BCS not taken", b"\xb0\x00", 32),
    ("LBRA", b"\x83\x01\x00", 32),
    ("BBR0 taken", b"\x0f\xfb\x00", 32),
    ("BBS0 not taken", b"\x8f\xfb\x00", 32),
    ("RMB0 zp", b"\x07\xfa", 32),
    ("PHA + PLA", b"\x48\x68", 32),
    ("PHW # + 2 PLA", b"\xf4\x00\x00\x68\x68", 32),
    ("JSR + RTS", None, 32),
    ("JMP", None, 32),
    ("LDQ zp", b"\x42\x42\xa5\xfb", 32),
    ("LDQ abs", b"\x42\x42" + absolute(0xAD), 32),
    ("LDQ [zp],Z", b"\x42\x42\xea\xb2\xf5", 32),   # the zeros there keep Z
    ("STQ abs", b"\x42\x42" + absolute(0x8D), 32),
    ("ADCQ abs", b"\x42\x42" + absolute(0x6D), 32),
    ("LDA $D021", absolute(0xAD, 0xD021), 32),
    ("STA $D020", absolute(0x8D, 0xD020), 32),
    ("LDA colour RAM", absolute(0xAD, 0xD800), 32),
    ("LDA ROM", absolute(0xAD, 0xE000), 32),
    # Three instructions around the trap: getversion through $D640.
    ("hypervisor trap", b"\xa9\x00\x8d\x40\xd6\xb8", 1),
]
DMA_TESTS = ["DMA fill 32 KB", "DMA copy 32 KB", "10 frames"]
SETUP_X1 = {"LDA abs,X page"}
SWEEPS = [
    # (name, positions, H640, V400, is Y)
    ("X", 512, 0, 0, 0),
    ("X with H640", 1024, 1, 0, 0),
    ("Y", 256, 0, 0, 1),
    ("Y with V400", 1024, 0, 1, 1),
]


class Asm:
    """Bytes with labels; just what this program needs."""

    def __init__(self, base):
        self.base, self.out, self.labels, self.fix = base, bytearray(), {}, []

    @property
    def pc(self):
        return self.base + len(self.out)

    def label(self, name):
        assert name not in self.labels, name
        self.labels[name] = self.pc

    def b(self, *bytes_):
        self.out += bytes(bytes_)

    def ref(self, op, target, kind="abs", plus=0):
        """An instruction with an address: abs, rel8, rel16, lo or hi."""
        self.b(op)
        self.fix.append((len(self.out), target, kind, plus))
        self.out += bytes(2 if kind in ("abs", "rel16") else 1)

    def finish(self):
        for at, target, kind, plus in self.fix:
            v = (self.labels[target] if isinstance(target, str) else target) + plus
            here = self.base + at
            if kind == "abs":
                self.out[at:at + 2] = struct.pack("<H", v)
            elif kind == "rel16":
                self.out[at:at + 2] = struct.pack("<h", v - (here + 1))
            elif kind == "rel8":
                self.out[at] = struct.pack("<b", v - (here + 1))[0]
            else:
                self.out[at] = v & 0xFF if kind == "lo" else v >> 8
        return bytes(self.out)

    # The instructions used by hand.
    def lda(self, v): self.b(0xA9, v)
    def lda_a(self, a, plus=0): self.ref(0xAD, a, plus=plus)
    def sta(self, a, plus=0): self.ref(0x8D, a, plus=plus)
    def poke(self, a, v): self.lda(v); self.sta(a)
    def jsr(self, a): self.ref(0x20, a)
    def bne(self, a): self.ref(0xD0, a, "rel8")
    def beq(self, a): self.ref(0xF0, a, "rel8")
    def bpl(self, a): self.ref(0x10, a, "rel8")
    def bmi(self, a): self.ref(0x30, a, "rel8")
    def rts(self): self.b(0x60)


def program():
    a = Asm(CODE)
    a.b(0x78, 0xD8)                             # SEI, CLD
    # The VIC-IV as BASIC left it, and the board.
    a.b(0xA2, 0x7F)
    a.label("regs")
    a.ref(0xBD, 0xD000)
    a.ref(0x9D, RES + R_REGS)
    a.b(0xCA)
    a.bpl("regs")
    a.b(0xA2, 0x0F)
    a.label("ids")
    a.ref(0xBD, 0xD628)
    a.ref(0x9D, RES + R_ID)
    a.b(0xCA)
    a.bpl("ids")
    # Zero page $F5-$FE: kept, then zeros, at $FB a pointer to SCRATCH and
    # at $F5 one to 16 bytes behind it, which stay zero.
    a.b(0xA2, 0x09)
    a.label("keep")
    a.b(0xB5, 0xF5)
    a.ref(0x9D, "zpkeep")
    a.b(0xA9, 0x00, 0x95, 0xF5, 0xCA)
    a.bpl("keep")
    a.b(0xA9, HI, 0x85, 0xFC, 0x85, 0xF6, 0xA9, 0x10, 0x85, 0xF5)
    a.lda_a(0x0000)
    a.sta("ddrkeep")
    a.poke(0xDD0D, 0x7F)                        # no NMIs from CIA 2
    a.lda_a(0xD05D)                             # no hot registers
    a.b(0x29, 0x7F)
    a.sta(0xD05D)
    sweeps(a)
    questions(a)
    timing(a)
    # Everything back.
    a.jsr("fast")
    for r in [0x10, 0x15, 0x17, 0x1B, 0x1C, 0x1D, 0x20, 0x31, 0x4D, 0x4F, 0x54, 0x55, 0x57,
              0x5F, 0x6B, 0x6C, 0x6D, 0x6E, 0x76, 0x77, 0x78]:
        a.lda_a(RES + R_REGS + r)
        a.sta(0xD000 + r)
    a.b(0xA2, 0x0F)
    a.label("spback")
    a.ref(0xBD, RES + R_REGS)
    a.ref(0x9D, 0xD000)
    a.b(0xCA)
    a.bpl("spback")
    a.lda_a(RES + R_REGS + 0x11)
    a.b(0x29, 0x7F)                             # bit 7 read as the raster
    a.sta(0xD011)
    a.lda_a(RES + R_REGS + 0x5D)
    a.sta(0xD05D)
    a.b(0xA2, 0x09)
    a.label("zpback")
    a.ref(0xBD, "zpkeep")
    a.b(0x95, 0xF5, 0xCA)
    a.bpl("zpback")
    a.lda_a("ddrkeep")
    a.sta(0x0000)
    a.b(0xA9, 0x00, 0xAA, 0xA8, 0x4B)           # A, X, Y, Z zero
    a.b(0x58)
    a.rts()
    routines(a)
    a.label("zpkeep")
    a.b(*bytes(10))
    a.label("ddrkeep")
    a.b(0)
    while a.pc % 64:
        a.b(0)
    a.label("column")                           # its left pixel, 21 rows
    a.b(*(b"\x80\0\0" * 21 + b"\0"))
    a.label("row")                              # its top row, 24 pixels
    a.b(*(b"\xff\xff\xff" + bytes(61)))
    for image in ("column", "row"):              # as sprite pointers count
        a.labels[image + "_nr"] = a.labels[image] // 64
    code = a.finish()
    assert a.pc <= SCRATCH, hex(a.pc)
    return code


def sweeps(a):
    """Eight sprites at eight neighbouring positions a step; the collision
    bits of each step are a byte of the sweep's 1024-bit map."""
    for r in (0x17, 0x1B, 0x1C, 0x1D, 0x55, 0x57, 0x6B):
        a.poke(0xD000 + r, 0)
    for r in (0x4D, 0x4F):                      # no tiling
        a.lda_a(0xD000 + r)
        a.b(0x29, 0x0F)
        a.sta(0xD000 + r)
    a.ref(0xA9, "pointers", "lo")
    a.sta(0xD06C)
    a.ref(0xA9, "pointers", "hi")
    a.sta(0xD06D)
    a.poke(0xD06E, 0x80)                        # 16-bit pointers in bank 0
    for n, (_, count, h640, v400, is_y) in enumerate(SWEEPS):
        image = "row" if is_y else "column"
        a.ref(0xA9, image + "_nr", "lo")
        a.b(0xA2, 0x0E)
        a.label(f"ptr{n}")
        a.ref(0x9D, "pointers")
        a.b(0x48)
        a.ref(0xA9, image + "_nr", "hi")
        a.ref(0x9D, "pointers", plus=1)
        a.b(0x68, 0xCA, 0xCA)
        a.bpl(f"ptr{n}")
        a.lda_a(0xD054)
        a.b(*((0x09, 0x10) if h640 else (0x29, 0xEF)))
        a.sta(0xD054)
        a.poke(0xD076, 0xFF if v400 else 0)
        for r in (0x10, 0x5F, 0x77, 0x78):
            a.poke(0xD000 + r, 0)
        # The other coordinate: over the character with room to spare.
        a.lda(16 if is_y else 45)
        a.b(0xA2, 0x0E)
        a.label(f"other{n}")
        a.ref(0x9D, 0xD000 if is_y else 0xD001)
        a.b(0xCA, 0xCA)
        a.bpl(f"other{n}")
        a.poke(0xD015, 0xFF)
        a.b(0xA0, 0x00)                         # Y: the step
        a.label(f"step{n}")
        a.b(0x98, 0x0A, 0x0A, 0x0A)             # position = step * 8
        a.b(0xA2, 0x00)
        a.label(f"set{n}")
        a.ref(0x9D, 0xD001 if is_y else 0xD000)
        a.b(0x1A, 0xE8, 0xE8, 0xE0, 0x10)
        a.bne(f"set{n}")
        for bit, reg in ((0x20, 0xD077 if is_y else 0xD010), (0x40, 0xD078 if is_y else 0xD05F)):
            a.b(0xA2, 0x00, 0x98, 0x29, bit)
            a.beq(f"hi{n}_{bit}")
            a.b(0xCA)
            a.label(f"hi{n}_{bit}")
            a.ref(0x8E, reg)
        a.jsr("frame")
        a.lda_a(0xD01F)                         # forget what was before
        a.jsr("frame")
        a.lda_a(0xD01F)
        a.ref(0x99, RES + R_SWEEP + 128 * n)
        a.b(0xC8, 0xC0, count // 8)
        a.ref(0xD3, f"step{n}", "rel16")
    a.poke(0xD015, 0)


def questions(a):
    m = RES + R_MISC
    # 0-7: 1234 / 0; 8-15: 1 / 3 ($D768-$D76F).
    for k, (x, y) in enumerate([(1234, 0), (1, 3)]):
        for i, v in enumerate(struct.pack("<II", x, y)):
            a.poke(0xD770 + i, v)
        a.b(0xA2, 0x00)
        a.label(f"divwait{k}")                  # longer than the divider needs
        a.b(0xCA)
        a.bne(f"divwait{k}")
        a.b(0xA2, 0x07)
        a.label(f"div{k}")
        a.ref(0xBD, 0xD768)
        a.ref(0x9D, m + 8 * k)
        a.b(0xCA)
        a.bpl(f"div{k}")
    # 16: FRAMECOUNT, 17: after 85 written, 18: a frame later.
    a.jsr("frame")
    a.lda_a(0xD7FA)
    a.sta(m + 16)
    a.poke(0xD7FA, 0x55)
    a.lda_a(0xD7FA)
    a.sta(m + 17)
    a.jsr("frame")
    a.lda_a(0xD7FA)
    a.sta(m + 18)
    # 20-27: A and the flags after decimal additions.
    for k, (x, y) in enumerate([(0x99, 0x01), (0x50, 0x50), (0x79, 0x01), (0x0A, 0x05)]):
        a.b(0xF8, 0x18, 0xA9, x, 0x69, y, 0x08, 0xD8)
        a.sta(m + 20 + 2 * k)
        a.b(0x68)
        a.sta(m + 21 + 2 * k)


def timing(a):
    a.lda_a(0xD011)                             # no display fetches
    a.b(0x29, 0x6F)
    a.sta(0xD011)
    a.jsr("frame")
    a.poke("slot", (RES + R_TIME) & 0xFF)
    a.poke("slot+1", (RES + R_TIME) >> 8)
    for speed in ("fast", "c65", "slow"):
        a.jsr(speed)
        a.jsr("alltests")
    a.jsr("fast")
    for job in ("fill", "copy"):
        a.jsr("start")
        a.poke(0xD702, 0)
        a.ref(0xA9, job, "hi")
        a.sta(0xD701)
        a.ref(0xA9, job, "lo")
        a.sta(0xD705)
        a.jsr("stop")
    a.jsr("frame")
    a.jsr("start")
    a.b(0xA0, 10)
    a.label("ten")
    a.jsr("frame")
    a.b(0x88)
    a.bne("ten")
    a.jsr("stop")


def routines(a):
    a.label("frame")                            # until the raster wraps
    a.label("frame1")
    a.b(0x2C, 0x11, 0xD0)
    a.bpl("frame1")
    a.label("frame2")
    a.b(0x2C, 0x11, 0xD0)
    a.bmi("frame2")
    a.rts()
    for name, ddr, d031, d054 in (("fast", 65, 0x40, 0x40), ("c65", 64, 0x40, 0), ("slow", 64, 0, 0)):
        a.label(name)
        a.poke(0x0000, ddr)
        for reg, bit in ((0xD031, d031), (0xD054, d054)):
            a.lda_a(reg)
            a.b(*((0x09, 0x40) if bit else (0x29, 0xBF)))
            a.sta(reg)
        a.rts()
    a.label("start")                            # timer B counts A's underflows
    a.poke(0xDD0E, 0)
    a.poke(0xDD0F, 0)
    a.sta("count")
    a.lda(0xFF)
    for r in range(4, 8):
        a.sta(0xDD00 + r)
    a.poke(0xDD0F, 0x51)
    a.poke(0xDD0E, 0x11)
    a.lda(0)
    a.b(0xAA, 0xA8, 0x4B, 0x18)
    a.rts()
    a.label("stop")
    a.poke(0xDD0E, 0)
    a.b(0xA2, 0x03)
    a.label("stop1")
    a.ref(0xBD, 0xDD04)
    a.b(0x49, 0xFF)
    a.b(0x9D)
    a.label("slot")
    a.labels["slot+1"] = a.pc + 1
    a.b(0, 0, 0xCA)
    a.bpl("stop1")
    a.b(0x18)
    a.lda_a("slot")
    a.b(0x69, 0x04)
    a.sta("slot")
    a.ref(0x90, "stop2", "rel8")
    a.ref(0xEE, "slot+1")
    a.label("stop2")
    a.rts()
    a.label("count")
    a.b(0)
    a.label("sub")
    a.rts()
    a.label("alltests")
    for i, (name, code, copies) in enumerate(TESTS):
        a.jsr("start")
        if name in SETUP_X1:
            a.b(0xE8)
        a.label(f"t{i}")
        for _ in range(copies):
            if name == "JSR + RTS":
                a.jsr("sub")
            elif name == "JMP":
                a.ref(0x4C, a.pc + 3)
            else:
                a.b(*code)
        a.ref(0xCE, "count")
        a.ref(0xD3, f"t{i}", "rel16")
        a.jsr("stop")
    a.rts()
    # Enhanced DMA jobs, F018B lists: 32 KB at $40000, then to $48000.
    a.label("fill")
    a.b(0x0B, 0x00, 0x03, 0x00, 0x80, 0x55, 0, 0, 0, 0, 4, 0, 0, 0)
    a.label("copy")
    a.b(0x0B, 0x00, 0x00, 0x00, 0x80, 0, 0, 4, 0x00, 0x80, 4, 0, 0, 0)
    a.label("pointers")
    a.b(*bytes(16))


# --- the BASIC part ---------------------------------------------------------

TOKENS = {"FOR": b"\x81", "NEXT": b"\x82", "IF": b"\x8b", "THEN": b"\xa7", "PRINT": b"\x99",
          "SYS": b"\x9e", "TO": b"\xa4", "PEEK": b"\xc2", "AND": b"\xaf", "END": b"\x80",
          "CHR$": b"\xc7", "=": b"\xb2", "+": b"\xaa", "-": b"\xab", "*": b"\xac", "<": b"\xb3",
          ">": b"\xb1", "^": b"\xae", "SCNCLR": b"\xe8", "BANK": b"\xfe\x02",
          "BSAVE": b"\xfe\x10", "READ": b"\x87", "DATA": b"\x83"}


def tokenise(text):
    out, i, quote = bytearray(), 0, False
    words = sorted(TOKENS, key=len, reverse=True)
    while i < len(text):
        if text[i] == '"':
            quote = not quote
        word = None if quote else next((w for w in words if text.startswith(w, i)), None)
        if word:
            out += TOKENS[word]
            i += len(word)
        else:
            out += text[i].encode("ascii")
            i += 1
    return bytes(out)


def basic():
    sweep = RES + R_SWEEP
    lines = [
        (10, 'PRINT CHR$(147);CHR$(18);" ";CHR$(146)'),
        (20, 'FOR I=1 TO 10:PRINT:NEXT:PRINT "                    MEASURING, ABOUT 20 SECONDS"'),
        (30, f'BANK 0:SYS {CODE}'),
        (40, 'SCNCLR:PRINT "MIMIC MEASUREMENTS FOR THE MEGA65":PRINT'),
        (50, f'FOR S=0 TO {len(SWEEPS) - 1}:READ N$:F=-1:L=-1:FOR I=0 TO 127'),
        (60, f'V=PEEK({sweep}+S*128+I):IF V=0 THEN 90'),
        (70, 'FOR B=0 TO 7:IF (V AND 2^B)=0 THEN 80'),
        (75, 'L=I*8+B:IF F<0 THEN F=L'),
        (80, 'NEXT B'),
        (90, 'NEXT I:PRINT "SPRITE ";N$;F;"TO";L:NEXT S:PRINT'),
        (100, f'BSAVE "@RESULTS",P{RES} TO P{RES + R_END},B0'),
        (110, 'PRINT:PRINT "SAVED AS RESULTS: ";DS$'),
        (120, 'DATA ' + ",".join(n.upper() for n, *_ in SWEEPS)),
    ]
    out, at = bytearray(), BASIC
    for number, text in lines:
        body = tokenise(text) if not text.startswith("DATA") else b"\x83" + text[4:].encode()
        at += 5 + len(body)
        out += struct.pack("<HH", at, number) + body + b"\0"
    return bytes(out + b"\0\0")


def prg():
    code = program()
    head = basic()
    assert BASIC + len(head) <= CODE
    image = bytearray(CODE - BASIC) + code
    image[:len(head)] = head
    image += bytes(RES - BASIC - len(image))
    image += (MAGIC + bytes([VERSION, len(TESTS)])).ljust(16, b"\0")
    return struct.pack("<H", BASIC) + bytes(image)


# --- the D81 ----------------------------------------------------------------

def offset(track, sector):
    return ((track - 1) * 40 + sector) * 256


def d81(name, files):
    data = bytearray(80 * 40 * 256)
    used = {(40, s) for s in range(4)}
    free = [(t, s) for t in [*range(39, 0, -1), *range(41, 81)] for s in range(40)]
    directory = bytearray(256)
    directory[1] = 0xFF
    for n, (fname, content) in enumerate(files):
        chunks = [content[i:i + 254] for i in range(0, len(content), 254)]
        place, free = free[:len(chunks)], free[len(chunks):]
        used.update(place)
        for i, c in enumerate(chunks):
            link = bytes(place[i + 1]) if i + 1 < len(chunks) else bytes([0, len(c) + 1])
            o = offset(*place[i])
            data[o:o + 2 + len(c)] = link + c
        e = n * 32
        directory[e + 2] = 0x82
        directory[e + 3:e + 5] = bytes(place[0])
        directory[e + 5:e + 21] = fname.ljust(16, b"\xa0")
        directory[e + 30:e + 32] = struct.pack("<H", len(chunks))
    ident = b"65"
    header = bytes([40, 3, 0x44, 0]) + name.ljust(16, b"\xa0") + b"\xa0\xa0" + ident + b"\xa03D\xa0\xa0"
    data[offset(40, 0):offset(40, 0) + len(header)] = header
    for half in range(2):
        b = bytearray(256)
        b[:7] = bytes([40, 2] if half == 0 else [0, 0xFF]) + b"\x44\xbb" + ident + b"\xc0"
        for i in range(40):
            bits = [(1 + i + 40 * half, s) not in used for s in range(40)]
            b[0x10 + 6 * i] = sum(bits)
            for s, f in enumerate(bits):
                b[0x11 + 6 * i + s // 8] |= f << (s % 8)
        data[offset(40, 1 + half):offset(40, 2 + half)] = b
    data[offset(40, 3):offset(40, 4)] = directory
    return bytes(data)


def read_file(data, name):
    t, s = 40, 3
    for _ in range(40):
        d = data[offset(t, s):offset(t, s) + 256]
        for e in range(0, 256, 32):
            if d[e + 2] & 0x80 and d[e + 5:e + 21].rstrip(b"\xa0") == name:
                return chain(data, d[e + 3], d[e + 4])
        if d[0] == 0:
            break
        t, s = d[0], d[1]
    sys.exit(f"no file {name.decode()} on the disk: was the program run?")


def chain(data, t, s):
    out = b""
    for _ in range(3200):
        if not (1 <= t <= 80 and s < 40):
            sys.exit("the file RESULTS has a broken chain")
        d = data[offset(t, s):offset(t, s) + 256]
        if d[0] == 0:
            return out + d[2:d[1] + 1]
        out += d[2:]
        t, s = d[0], d[1]
    sys.exit("the file RESULTS has a broken chain")


# --- the results --------------------------------------------------------------

REG_NAMES = {0x48: "top border", 0x4A: "bottom border", 0x4C: "text X", 0x4E: "text Y"}


def ranges(bits, count):
    hits = [i for i in range(count) if bits[i // 8] >> (i % 8) & 1]
    out = []
    for h in hits:
        if out and out[-1][1] == h - 1:
            out[-1][1] = h
        else:
            out.append([h, h])
    return " ".join(f"{a}-{b}" for a, b in out) or "none"


def decode(path):
    with open(path, "rb") as f:
        raw = read_file(f.read(), b"RESULTS")[2:]
    if raw[:8] != MAGIC or raw[8] != VERSION or raw[9] != len(TESTS):
        sys.exit(f"{path}: not the results of this version of the tool")
    regs = raw[R_REGS:R_REGS + 128]
    out = []
    for r, name in REG_NAMES.items():
        out.append((f"{name} (${0xD000 + r:04X})", str(regs[r] | (regs[r + 1] & 0x0F) << 8)))
    out.append(("side border ($D05C)", str(regs[0x5C] | (regs[0x5D] & 0x3F) << 8)))
    volatile = {0x11, 0x12, 0x19, 0x1E, 0x1F, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F,
                0x50, 0x51, 0x52, 0x53, 0x5C, 0x5D}
    for r in range(0x80):
        if r not in volatile:
            out.append((f"${0xD000 + r:04X}", f"${regs[r]:02X}"))
    out.append(("board ($D628-$D637)", raw[R_ID:R_ID + 16].hex()))
    for n, (name, count, *_) in enumerate(SWEEPS):
        at = R_SWEEP + 128 * n
        out.append((f"sprite {name} touches at", ranges(raw[at:at + 128], count)))
    m = raw[R_MISC:R_MISC + 32]
    for k, name in enumerate(["1234 / 0", "1 / 3"]):
        frac, whole = struct.unpack_from("<II", m, 8 * k)
        out.append((name, f"${whole:08X}.{frac:08X}"))
    kept = (m[17] - m[16]) & 0xFF <= 1
    out.append(("FRAMECOUNT written", "ignored" if kept else f"${m[16]:02X} -> ${m[17]:02X} -> ${m[18]:02X}"))
    for k, name in enumerate(["99+01", "50+50", "79+01", "0A+05"]):
        p = m[21 + 2 * k]
        flags = "".join(c for c, b in zip("NVZC", (0x80, 0x40, 0x02, 0x01)) if p & b)
        out.append((f"decimal {name}", f"${m[20 + 2 * k]:02X} {flags or '-'}"))
    total = len(TESTS) * len(SPEEDS) + len(DMA_TESTS)
    t = struct.unpack_from(f"<{total}I", raw, R_TIME)
    frame = t[-1] / 10
    out.append(("microseconds a frame (CIA)", f"{frame:.1f}"))
    # CPU cycles in a CIA cycle, by what a frame has of both: 312 lines of
    # 2596 (40.5 MHz) or 221 (3.5 MHz) CPU cycles in PAL, 263 of 2574 or 228
    # in NTSC, as mimic counts them.
    lines, fast, c65 = (263, 2574, 228) if regs[0x6F] & 0x80 else (312, 2596, 221)
    per_us = {"40 MHz": lines * fast / frame, "3.5 MHz": lines * c65 / frame, "1 MHz": 1.0}
    for i, speed in enumerate(SPEEDS):
        empty = t[i * len(TESTS)]
        out.append((f"{speed}: empty loop", f"{empty * per_us[speed] / LOOPS:.2f}"))
        for j, (name, _, copies) in enumerate(TESTS[1:], 1):
            cycles = (t[i * len(TESTS) + j] - empty) * per_us[speed] / (LOOPS * copies)
            out.append((f"{speed}: {name}", f"{cycles:.2f}"))
    for name, v in zip(DMA_TESTS[:2], t[-3:-1]):
        out.append((f"{name}, clocks a byte", f"{v * per_us['40 MHz'] / 0x8000:.3f}"))
    return out


def differs(a, b):
    """Times may differ by the timers' grain."""
    try:
        x, y = float(a), float(b)
    except ValueError:
        return a != b
    return abs(x - y) > max(0.03, 0.005 * abs(y))


def results(path, other):
    mine = decode(path)
    if not other:
        for name, v in mine:
            print(f"{name:34} {v}")
        return
    theirs, n = decode(other), 0
    print(f"{'':34} {'this':>24} {'against':>24}")
    for (name, a), (_, b) in zip(mine, theirs):
        d = differs(a, b)
        n += d
        print(f"{name:34} {a:>24} {b:>24}{'  <--' if d else ''}")
    print(f"{n} of {len(mine)} differ")


def main():
    args = sys.argv[1:]
    if len(args) == 2 and args[0] == "build":
        with open(args[1], "wb") as f:
            f.write(d81(b"MIMIC MEASURE", [(b"MEASURE", prg())]))
    elif len(args) in (2, 4) and args[0] == "results" and args[2:3] in ([], ["--against"]):
        results(args[1], args[3] if len(args) == 4 else None)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
