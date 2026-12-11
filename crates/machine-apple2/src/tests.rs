use super::*;

#[test]
fn the_printer_card_in_slot_1_prints() {
    let mut config = MachineConfig::default();
    config.options.insert("roms".into(), "stub".into());
    assert_ne!(Apple2::new(&config).unwrap().board.slot_peek(0xc100), 0x48);
    config.options.insert("printer".into(), "on".into());
    let mut m = Apple2::new(&config).unwrap();
    // The firmware shows in the slot's page.
    assert_eq!(m.board.slot_peek(0xc100), 0x48);
    assert_eq!(m.board.read(0xc110, &None), 0x48);
    assert_eq!(m.board.slot_peek(0xc1ff), 0xff);
    // A read of the latch prints nothing, a write does.
    m.board.read(0xc090, &None);
    assert!(m.board.printer.as_ref().unwrap().epson().page().is_none());
    m.board.write(0xc090, b'A', &None);
    assert!(m.board.printer.as_ref().unwrap().epson().page().is_some());
    let s = m.save_state();
    m.load_state(&s).unwrap();
    assert!(m.board.printer.as_ref().unwrap().epson().page().is_some());
}
