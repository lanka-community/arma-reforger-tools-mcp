use super::vdf::{Block, Node};

pub trait Walk {
    fn block_at(&self, keys: &[&str]) -> Option<&Block>;

    fn blocks(&self) -> impl Iterator<Item = (&str, &Block)>;
}

impl Walk for Block {
    fn block_at(&self, keys: &[&str]) -> Option<&Block> {
        keys.iter().try_fold(self, |block, key| block.block(key))
    }

    fn blocks(&self) -> impl Iterator<Item = (&str, &Block)> {
        self.into_iter().filter_map(|(name, node)| match node {
            Node::Block(block) => Some((name, block)),
            Node::Text(_) => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam::vdf::parse;

    #[test]
    fn walks_keys_blocks_and_escapes_of_a_steam_file() {
        let part_of_steam_2026_localconfig_with_a_comment = "\"UserLocalConfigStore\"\n{\n\t// apps\n\t\"apps\"\n\t{\n\t\t\"1874880\"\n\t\t{\n\
                    \t\t\t\"LaunchOptions\"\t\t\"-addonDownloadDir \\\"D:\\\\DownloadedMods\\\"\"\n\
                    \t\t}\n\t}\n}\n";

        let top = parse(part_of_steam_2026_localconfig_with_a_comment).unwrap();

        let app = top
            .block_at(&["userlocalconfigstore", "Apps", "1874880"])
            .unwrap();
        assert_eq!(
            app.text("launchoptions"),
            Some(r#"-addonDownloadDir "D:\DownloadedMods""#)
        );
    }

    #[test]
    fn lists_only_the_blocks_of_a_block() {
        let top = parse("\"a\" \"text\" \"b\" { } \"c\" { \"d\" \"e\" }").unwrap();

        let names: Vec<&str> = top.blocks().map(|(name, _)| name).collect();

        assert_eq!(names, ["b", "c"]);
    }
}
