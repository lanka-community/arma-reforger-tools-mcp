use std::fmt;

const PROTOCOL_VERSION: i32 = 1;

const CLIENT_ID: &str = "reforger";

const CONTENT_TYPE: &str = "JsonRPC";

pub(super) const MAX_ANSWER_BYTES: usize = 16 * 1024 * 1024;

pub(super) fn request(payload: &str) -> Vec<u8> {
    let mut bytes = PROTOCOL_VERSION.to_le_bytes().to_vec();
    for text in [CLIENT_ID, CONTENT_TYPE, payload] {
        push_string(&mut bytes, text);
    }
    bytes
}

pub(super) fn answer(bytes: &[u8]) -> Result<(String, String), BadBytes> {
    let (status, rest) = read_string(bytes)?;
    if rest.is_empty() {
        return Ok((status, String::new()));
    }
    let (payload, rest) = read_string(rest)?;
    if !rest.is_empty() {
        return Err(BadBytes::ExtraBytes { count: rest.len() });
    }
    Ok((status, payload))
}

pub(super) fn push_string(bytes: &mut Vec<u8>, text: &str) {
    let len = u32::try_from(text.len()).unwrap_or(u32::MAX);
    bytes.extend_from_slice(&len.to_le_bytes());
    bytes.extend_from_slice(text.as_bytes());
}

#[derive(Debug)]
pub enum BadBytes {
    Ends,
    ExtraBytes { count: usize },
    NotUtf8,
}

impl fmt::Display for BadBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ends => write!(f, "it ends in the middle of a string"),
            Self::ExtraBytes { count } => write!(f, "it has {count} bytes after the payload"),
            Self::NotUtf8 => write!(f, "a string in it is not UTF-8"),
        }
    }
}

fn read_string(bytes: &[u8]) -> Result<(String, &[u8]), BadBytes> {
    let (len, rest) = bytes.split_first_chunk::<4>().ok_or(BadBytes::Ends)?;
    let len = usize::try_from(u32::from_le_bytes(*len)).map_err(|_| BadBytes::Ends)?;
    let (text, rest) = rest.split_at_checked(len).ok_or(BadBytes::Ends)?;
    let text = String::from_utf8(text.to_vec()).map_err(|_| BadBytes::NotUtf8)?;
    Ok((text, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_request_as_the_wiki_shows_it() {
        let bytes = request("{}");

        let mut expected = vec![1, 0, 0, 0];
        expected.extend_from_slice(&[8, 0, 0, 0]);
        expected.extend_from_slice(b"reforger");
        expected.extend_from_slice(&[7, 0, 0, 0]);
        expected.extend_from_slice(b"JsonRPC");
        expected.extend_from_slice(&[2, 0, 0, 0]);
        expected.extend_from_slice(b"{}");
        assert_eq!(bytes, expected);
    }

    #[test]
    fn counts_the_length_of_a_string_in_bytes_not_in_chars() {
        let bytes = request("é");

        assert_eq!(
            bytes.get(bytes.len() - 6..),
            Some(&[2, 0, 0, 0, 0xc3, 0xa9][..])
        );
    }

    #[test]
    fn reads_an_error_status_with_no_payload_as_a_whole_answer() {
        let (status, payload) = answer(b"\x12\x00\x00\x00Undefined API func").unwrap();

        assert_eq!(status, "Undefined API func");
        assert_eq!(payload, "");
    }

    #[test]
    fn reads_the_answer_that_workbench_gave_to_get_loaded_projects() {
        let workbench_1_6_answer_to_get_loaded_projects_with_bridgetest = b"\x02\x00\x00\x00Ok1\x00\x00\x00{\"Loaded Projects\":[\"ArmaReforger\",\"BridgeTest\"]}";

        let (status, payload) =
            answer(workbench_1_6_answer_to_get_loaded_projects_with_bridgetest).unwrap();

        assert_eq!(status, "Ok");
        assert_eq!(
            payload,
            r#"{"Loaded Projects":["ArmaReforger","BridgeTest"]}"#
        );
    }

    #[test]
    fn rejects_an_answer_that_ends_too_early() {
        for bytes in [
            &b""[..],
            b"\x02\x00",
            b"\x09\x00\x00\x00Ok",
            b"\x02\x00\x00\x00Ok\x05\x00",
        ] {
            assert!(matches!(answer(bytes), Err(BadBytes::Ends)), "{bytes:?}");
        }
    }

    #[test]
    fn rejects_bytes_after_the_payload() {
        assert!(matches!(
            answer(b"\x02\x00\x00\x00Ok\x02\x00\x00\x00{}xyz"),
            Err(BadBytes::ExtraBytes { count: 3 })
        ));
    }
}
