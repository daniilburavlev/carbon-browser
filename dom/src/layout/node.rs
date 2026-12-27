use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering::Relaxed;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u32);

#[derive(Clone, Debug, Default)]
pub struct NodeIdGen(Arc<AtomicU32>);

impl NodeIdGen {
    pub fn next(&self) -> NodeId {
        let id = self.0.fetch_add(1, Relaxed);
        NodeId(id)
    }
}
