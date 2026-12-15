const RESOURCES_RVA: u32 = 0x1000;
const RESOURCES_AT: usize = 512;
const RT_VERSION: u32 = 16;
const US_ENGLISH: u32 = 1033;
const SUBFOLDER: u32 = 0x8000_0000;
const BINARY_VALUE: u16 = 0;
const TEXT_VALUE: u16 = 1;

pub(super) fn exe_with_file_version(file_version: &str) -> Vec<u8> {
    let resources = resource_section(&version_info(file_version));
    let size = len_u32(&resources);

    let mut exe = vec![0; RESOURCES_AT];
    put(&mut exe, 0, b"MZ");
    put(&mut exe, 0x3c, &64_u32.to_le_bytes());

    let file_header = 64;
    put(&mut exe, file_header, b"PE\0\0");
    put(&mut exe, file_header + 4, &0x8664_u16.to_le_bytes());
    put(&mut exe, file_header + 6, &1_u16.to_le_bytes());
    put(&mut exe, file_header + 20, &240_u16.to_le_bytes());

    let optional_header = file_header + 24;
    put(&mut exe, optional_header, &0x20b_u16.to_le_bytes());
    put(&mut exe, optional_header + 108, &16_u32.to_le_bytes());
    let resource_directory = optional_header + 112 + 2 * 8;
    put(&mut exe, resource_directory, &u32s(&[RESOURCES_RVA, size]));

    let section = optional_header + 240;
    put(&mut exe, section, b".rsrc");
    put(
        &mut exe,
        section + 8,
        &u32s(&[size, RESOURCES_RVA, size, 512]),
    );

    exe.extend(resources);
    exe
}

fn resource_section(version_info: &[u8]) -> Vec<u8> {
    let mut section = Vec::new();
    section.extend(folder_with_one_entry(RT_VERSION, SUBFOLDER + 24));
    section.extend(folder_with_one_entry(1, SUBFOLDER + 48));
    section.extend(folder_with_one_entry(US_ENGLISH, 72));
    section.extend(u32s(&[RESOURCES_RVA + 88, len_u32(version_info), 0, 0]));
    section.extend(version_info);
    section
}

fn folder_with_one_entry(id: u32, offset: u32) -> Vec<u8> {
    let one_entry_with_an_id = 1 << 16;
    u32s(&[0, 0, 0, one_entry_with_an_id, id, offset])
}

fn version_info(file_version: &str) -> Vec<u8> {
    let game_1_9_0_42_has_1_9_0_0_here = u32s(&[
        0xfeef_04bd,
        0x0001_0000,
        0x0001_0009,
        0,
        0,
        0,
        0,
        0,
        0x4_0004,
        2,
        0,
        0,
        0,
    ]);
    let strings = [
        text_block("CompanyName", "Bohemia Interactive Studio"),
        text_block("FileDescription", "Arma Reforger game"),
        text_block("FileVersion", file_version),
        text_block("ProductName", "Arma Reforger"),
    ];
    let table = block("040904B0", TEXT_VALUE, 0, &[], &strings);
    let string_file_info = block("StringFileInfo", TEXT_VALUE, 0, &[], &[table]);
    block(
        "VS_VERSION_INFO",
        BINARY_VALUE,
        52,
        &game_1_9_0_42_has_1_9_0_0_here,
        &[string_file_info],
    )
}

fn text_block(key: &str, text: &str) -> Vec<u8> {
    let value = utf16_with_end(text);
    let chars = u16::try_from(value.len() / 2).unwrap();
    block(key, TEXT_VALUE, chars, &value, &[])
}

fn block(key: &str, kind: u16, value_len: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut block = vec![0; 2];
    block.extend(value_len.to_le_bytes());
    block.extend(kind.to_le_bytes());
    block.extend(utf16_with_end(key));
    for part in std::iter::once(value).chain(children.iter().map(Vec::as_slice)) {
        block.resize(block.len().next_multiple_of(4), 0);
        block.extend(part);
    }
    let len = u16::try_from(block.len()).unwrap();
    put(&mut block, 0, &len.to_le_bytes());
    block
}

fn utf16_with_end(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn u32s(numbers: &[u32]) -> Vec<u8> {
    numbers
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect()
}

fn put(bytes: &mut [u8], at: usize, part: &[u8]) {
    bytes[at..at + part.len()].copy_from_slice(part);
}

fn len_u32(bytes: &[u8]) -> u32 {
    u32::try_from(bytes.len()).unwrap()
}
