use allocation_counter::AllocationInfo;
use std::cell::RefCell;

#[derive(Debug, Clone, Copy)]
pub struct Record {
    pub stage: &'static str,
    pub len: usize,
    pub capacity: usize,
    pub node_bytes: usize,
    pub spine_bytes: usize,
    pub info: AllocationInfo,
}

const CAPACITY: usize = 16;
type Buffer = [Option<Record>; CAPACITY];

thread_local! {
    static TRACE: RefCell<Option<Buffer>> = const { RefCell::new(None) };
}

pub fn begin() {
    TRACE.with_borrow_mut(|slot| *slot = Some([None; CAPACITY]));
}

pub fn finish() -> Buffer {
    TRACE.with_borrow_mut(|slot| slot.take().unwrap())
}

pub(crate) fn capture(
    stage: &'static str,
    len: usize,
    capacity: usize,
    node_bytes: usize,
    spine_bytes: usize,
) {
    TRACE.with_borrow_mut(|slot| {
        if let Some(records) = slot {
            let entry = records
                .iter_mut()
                .find(|r| r.is_none())
                .expect("trace overflow");
            *entry = Some(Record {
                stage,
                len,
                capacity,
                node_bytes,
                spine_bytes,
                info: allocation_counter::read_current_measurement(),
            });
        }
    });
}
