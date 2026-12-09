use super::vdf::{Block, Node};

impl Block {
    pub fn block_at(&self, keys: &[&str]) -> Option<&Block> {
        keys.iter().try_fold(self, |block, key| block.block(key))
    }

    pub fn blocks(&self) -> impl Iterator<Item = (&str, &Block)> {
        self.0.iter().filter_map(|(name, node)| match node {
            Node::Block(block) => Some((name.as_str(), block)),
            Node::Text(_) => None,
        })
    }
}
