const TABLE: &[u8] = include_bytes!("../../stream/cjk.bin");
const SHIFT: usize = 6;
const DATA: usize = 3 + (0x110000 >> SHIFT);

const SPACE: u8 = 1;
const PUNCT: u8 = 2;
const CJK: u8 = 4;
const IDEOGRAPHIC_SELECTOR: u8 = 8;
const SEPARATOR: u8 = 16;
const QUOTE: u8 = 32;

const _: () = {
    assert!(TABLE[0] == 1 && TABLE[1] as usize == SHIFT && TABLE[2] == 1);
    let mut i = 3;
    while i < DATA {
        assert!(DATA + ((TABLE[i] as usize + 1) << SHIFT) <= TABLE.len());
        i += 1;
    }
};

fn lookup(c: char) -> u8 {
    let scalar = c as usize;
    let page = TABLE[3 + (scalar >> SHIFT)] as usize;
    TABLE[DATA + (page << SHIFT) + (scalar & ((1 << SHIFT) - 1))]
}

pub(super) fn directions(before: char, after: char, base: Option<char>) -> (bool, bool) {
    let mut left = lookup(before);
    let right = lookup(after);
    let east = if matches!(before, '\u{fe00}'..='\u{fe0e}') {
        let flags = lookup(base.unwrap_or(' '));
        if flags & SEPARATOR == 0 {
            left = flags;
        }
        flags & CJK != 0 || (before == '\u{fe01}' && flags & QUOTE != 0)
    } else {
        left & (CJK | IDEOGRAPHIC_SELECTOR) != 0
    };
    if (left | right) & SPACE != 0 {
        return (right & SPACE == 0, left & SPACE == 0);
    }
    if east || right & CJK != 0 || (left ^ right) & PUNCT == 0 {
        return (true, true);
    }
    (left & PUNCT != 0, right & PUNCT != 0)
}
