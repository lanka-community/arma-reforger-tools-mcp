#[derive(Debug, PartialEq, Eq)]
pub struct ModFolder<'a> {
    pub name: &'a str,

    pub id: &'a str,
}

impl<'a> ModFolder<'a> {
    pub fn parse(folder: &'a str) -> Option<Self> {
        let (name, id) = folder.rsplit_once('_')?;
        (!name.is_empty() && id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()))
            .then_some(Self { name, id })
    }

    pub fn is(&self, id: &str) -> bool {
        self.id.eq_ignore_ascii_case(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_a_name_that_is_not_empty_and_an_id_of_16_hex_digits() {
        assert_eq!(
            ModFolder::parse("tvt_Lobby_6aa81ee549f50cb7"),
            Some(ModFolder {
                name: "tvt_Lobby",
                id: "6aa81ee549f50cb7"
            })
        );
        for folder in [
            "_6AA81EE549F50CB7",
            "tvtLobby_6AA81EE549F50CB",
            "tvtLobby_6AA81EE549F50CBX",
            "tvtLobby6AA81EE549F50CB7",
            "saves",
        ] {
            assert_eq!(ModFolder::parse(folder), None, "{folder}");
        }
    }

    #[test]
    fn compares_ids_without_regard_to_capital_letters() {
        let folder = ModFolder::parse("tvtLobby_6aa81ee549f50cb7").unwrap();
        assert!(folder.is("6AA81EE549F50CB7"));
        assert!(!folder.is("5965770215E93269"));
    }
}
