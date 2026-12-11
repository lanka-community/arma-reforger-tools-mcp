use super::*;

const RADIO_BASE: &str = "GenericEntity : \"{C95E11C60810F432}Prefabs/Items/Core/Item_Base.et\" {
 ID \"508AB2013EEE1E00\"
 components {
  BaseRadioComponent \"{5A30BAE7673C63CA}\" {
  }
  InventoryItemComponent \"{5222EB4D0C73006B}\" {
   Attributes SCR_ItemAttributeCollection \"{5222EB4D0A2B466B}\" {
    CommonItemType \"RADIO\"
    m_SlotType SLOT_GADGETS_STORAGE
   }
  }
 }
}
";

const DEPLOYABLE_BASE: &str =
    "GenericEntity : \"{5879D8E9C56E358D}Prefabs/Items/Core/Radio_base.et\" {
 ID \"508AB2013EEE1E00\"
 components {
  BaseRadioComponent \"{5A30BAE7673C63CA}\" {
   \"Encryption key\" \"chickenNuggets\"
   Transceivers {
    RadioTransceiver \"{5EA4A89F0D06E18F}\" {
     ChannelFrequency 48000
     \"Transmitting Range\" 2000
    }
   }
  }
  SCR_DeployableInventoryItemInventoryComponent \"{5222EB4D0C73006B}\" {
   Attributes SCR_ItemAttributeCollection \"{5222EB4D0A2B466B}\" {
    m_SlotType SLOT_BACKPACK
   }
  }
 }
}
";

const ANPRC77: &str = "GenericEntity : \"{5879D8E9C56E358E}Prefabs/Items/Equipment/Radios/Radio_Deployable_Base.et\" {
 ID \"508AB2013EEE1E00\"
 components {
  BaseRadioComponent \"{5A30BAE7673C63CA}\" {
   \"Turned on\" 1
   Transceivers {
    RadioTransceiver \"{5EA4A89F0D06E18F}\" {
     \"Frequency resolution\" 200
    }
    RadioTransceiver \"{5E06C824E007EA8F}\" {
     \"Transmitting Range\" 2000
    }
   }
  }
 }
}
";

#[test]
fn reads_the_parent_path_from_the_first_line() {
    let child = Prefab::parse(ANPRC77).unwrap();
    let root = Prefab::parse("GenericEntity {\n ID \"1\"\n}\n").unwrap();

    assert_eq!(
        child.parent(),
        Some("{5879D8E9C56E358E}Prefabs/Items/Equipment/Radios/Radio_Deployable_Base.et")
    );
    assert_eq!(root.parent(), None);
}

#[test]
fn merges_the_transceivers_of_the_radio_chain_by_guid() {
    let chain = [RADIO_BASE, DEPLOYABLE_BASE, ANPRC77].map(|text| Prefab::parse(text).unwrap());

    let text = Merged::new(&chain).render();

    let expected = "GenericEntity {  // [0]
 ID \"508AB2013EEE1E00\"  // [2]
 components {  // [0]
  BaseRadioComponent \"{5A30BAE7673C63CA}\" {  // [0]
   \"Encryption key\" \"chickenNuggets\"  // [1]
   Transceivers {  // [1]
    RadioTransceiver \"{5EA4A89F0D06E18F}\" {  // [1]
     ChannelFrequency 48000  // [1]
     \"Transmitting Range\" 2000  // [1]
     \"Frequency resolution\" 200  // [2]
    }
    RadioTransceiver \"{5E06C824E007EA8F}\" {  // [2]
     \"Transmitting Range\" 2000  // [2]
    }
   }
   \"Turned on\" 1  // [2]
  }
  SCR_DeployableInventoryItemInventoryComponent \"{5222EB4D0C73006B}\" {  // [0], this header from [1]
   Attributes SCR_ItemAttributeCollection \"{5222EB4D0A2B466B}\" {  // [0]
    CommonItemType \"RADIO\"  // [0]
    m_SlotType SLOT_BACKPACK  // [1]
   }
  }
 }
}
";
    assert_eq!(text, expected);
}

#[test]
fn replaces_a_list_of_plain_values_as_a_whole() {
    let parent = "Action {\n ParentContextList {\n  \"default\" \"extra\"\n }\n Duration 5\n}\n";
    let child = "Action : \"Parent.conf\" {\n ParentContextList {\n  \"knob_channel\"\n }\n}\n";
    let chain = [parent, child].map(|text| Prefab::parse(text).unwrap());

    let text = Merged::new(&chain).render();

    assert_eq!(
        text,
        "Action {  // [0]\n ParentContextList {  // [0]\n  \"knob_channel\"  // [1]\n }\n \
         Duration 5  // [0]\n}\n"
    );
}

#[test]
fn replaces_an_object_value_that_gets_a_new_guid() {
    let parent =
        "E {\n Info UIInfo \"{1111111111111111}\" {\n  Name \"old\"\n  Icon \"a\"\n }\n}\n";
    let child =
        "E : \"P.et\" {\n Info SCR_UIInfo \"{2222222222222222}\" {\n  Name \"new\"\n }\n}\n";
    let chain = [parent, child].map(|text| Prefab::parse(text).unwrap());

    let text = Merged::new(&chain).render();

    assert_eq!(
        text,
        "E {  // [0]\n Info SCR_UIInfo \"{2222222222222222}\" {  // [1]\n  Name \"new\"  // [1]\n \
         }\n}\n"
    );
}

#[test]
fn merges_list_items_without_a_guid_by_their_name() {
    let parent = "E {\n SoundPoints {\n  SoundPointInfo RadioPosition {\n   Offset 0 1 0\n   \
                  PivotID \"a\"\n  }\n }\n}\n";
    let child = "E : \"P.et\" {\n SoundPoints {\n  SoundPointInfo RadioPosition {\n   Offset 0 2 0\n  \
                 }\n }\n}\n";
    let chain = [parent, child].map(|text| Prefab::parse(text).unwrap());

    let text = Merged::new(&chain).render();

    assert_eq!(
        text,
        "E {  // [0]\n SoundPoints {  // [0]\n  SoundPointInfo RadioPosition {  // [0]\n   \
         Offset 0 2 0  // [1]\n   PivotID \"a\"  // [0]\n  }\n }\n}\n"
    );
}

#[test]
fn keeps_a_string_over_two_lines_as_one_value() {
    let prefab = Prefab::parse("E {\n Text \"one\ntwo\"\n Next 1\n}\n").unwrap();

    assert_eq!(
        Merged::new([&prefab]).render(),
        "E {  // [0]\n Text \"one\ntwo\"  // [0]\n Next 1  // [0]\n}\n"
    );
}

#[test]
fn keeps_braces_and_escaped_quotes_inside_a_string() {
    let prefab = Prefab::parse("E {\n Name \"a { \\\" } b\"\n}\n").unwrap();

    assert_eq!(
        Merged::new([&prefab]).render(),
        "E {  // [0]\n Name \"a { \\\" } b\"  // [0]\n}\n"
    );
}

#[test]
fn names_the_line_of_a_damaged_file() {
    let too_deep = format!("{}{}", "A {\n".repeat(70), "}\n".repeat(70));

    for (text, expected) in [
        ("E {\n Name \"open\n}\n", ParseError::OpenQuote { line: 2 }),
        ("E {\n}\n\"\n", ParseError::OpenQuote { line: 3 }),
        ("E {\n}\n}\n", ParseError::ExtraClose { line: 3 }),
        ("E {\n X {\n}\n", ParseError::NotClosed),
        (too_deep.as_str(), ParseError::TooDeep { line: 65 }),
        ("ID 1\n", ParseError::NoObject),
        ("A {\n}\nB {\n}\n", ParseError::NoObject),
    ] {
        assert_eq!(Prefab::parse(text).err(), Some(expected), "{text}");
    }
}

#[test]
fn merges_child_entities_by_their_id() {
    let parent = "E {\n {\n  GenericEntity : \"{1111111111111111}Prefabs/Chair.et\" {\n   \
                  ID \"5702D333D6BE6C97\"\n   coords 1 0 0\n   angles 0 90 0\n  }\n }\n}\n";
    let child = "E : \"P.et\" {\n {\n  GenericEntity : \"{1111111111111111}Prefabs/Chair.et\" {\n   \
                 ID \"5702D333D6BE6C97\"\n   coords 2 0 0\n  }\n  GenericEntity {\n   \
                 ID \"54FAC13F64B3CE23\"\n  }\n }\n}\n";
    let chain = [parent, child].map(|text| Prefab::parse(text).unwrap());

    let text = Merged::new(&chain).render();

    assert_eq!(
        text,
        "E {  // [0]\n {  // [0]\n  GenericEntity : \"{1111111111111111}Prefabs/Chair.et\" {  // [0]\n   \
         ID \"5702D333D6BE6C97\"  // [1]\n   coords 2 0 0  // [1]\n   angles 0 90 0  // [0]\n  }\n  \
         GenericEntity {  // [1]\n   ID \"54FAC13F64B3CE23\"  // [1]\n  }\n }\n}\n"
    );
}

#[test]
fn merges_the_entities_of_a_group_by_their_id() {
    let group = "$grp GenericEntity : \"{2222222222222222}Prefabs/Cot.et\"";
    let parent = format!(
        "E {{\n {{\n  {group} {{\n   {{\n    ID \"A\"\n    coords 1 0 0\n   }}\n   {{\n    \
         ID \"B\"\n    coords 2 0 0\n   }}\n  }}\n }}\n}}\n"
    );
    let child = format!(
        "E : \"P.et\" {{\n {{\n  {group} {{\n   {{\n    ID \"B\"\n    coords 5 0 0\n   }}\n  \
         }}\n }}\n}}\n"
    );
    let chain = [parent, child].map(|text| Prefab::parse(&text).unwrap());

    let text = Merged::new(&chain).render();

    assert_eq!(
        text,
        format!(
            "E {{  // [0]\n {{  // [0]\n  {group} {{  // [0]\n   {{  // [0]\n    ID \"A\"  // [0]\n    \
             coords 1 0 0  // [0]\n   }}\n   {{  // [0]\n    ID \"B\"  // [1]\n    coords 5 0 0  // [1]\n   \
             }}\n  }}\n }}\n}}\n"
        )
    );
}

#[test]
fn merges_list_items_without_a_guid_by_their_type_and_order() {
    let parent =
        "E {\n editorData {\n  RandomizationEditorData {\n   Min 1\n   Max 2\n  }\n }\n}\n";
    let child =
        "E : \"P.et\" {\n editorData {\n  RandomizationEditorData {\n   Max 3\n  }\n }\n}\n";
    let chain = [parent, child].map(|text| Prefab::parse(text).unwrap());

    let text = Merged::new(&chain).render();

    assert_eq!(
        text,
        "E {  // [0]\n editorData {  // [0]\n  RandomizationEditorData {  // [0]\n   \
         Min 1  // [0]\n   Max 3  // [1]\n  }\n }\n}\n"
    );
}
