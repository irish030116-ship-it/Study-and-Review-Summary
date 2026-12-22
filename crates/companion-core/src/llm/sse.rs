//! Server-Sent Events 해석기.

/// 네트워크 조각을 받아 완성된 `data` 이벤트를 돌려준다.
///
/// 한글은 UTF-8로 3바이트라서 조각 경계에서 글자가 잘릴 수 있다. 줄이 완성될 때까지
/// 바이트로 모았다가 문자열로 바꾸므로 글자가 깨지지 않는다.
#[derive(Default)]
pub struct SseParser {
    buffer: Vec<u8>,
    data: Vec<String>,
}

impl SseParser {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.buffer.extend_from_slice(chunk);
        let mut events = Vec::new();
        while let Some(end) = self.buffer.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.buffer.drain(..=end).collect();
            self.take_line(&line, &mut events);
        }
        events
    }

    /// 마지막 빈 줄 없이 연결을 끊는 서버도 있어서 남은 내용을 마저 돌려준다.
    pub fn finish(mut self) -> Vec<String> {
        let mut events = Vec::new();
        let rest = std::mem::take(&mut self.buffer);
        self.take_line(&rest, &mut events);
        self.dispatch(&mut events);
        events
    }

    fn take_line(&mut self, line: &[u8], events: &mut Vec<String>) {
        let line = String::from_utf8_lossy(line);
        let line = line.trim_end_matches(['\n', '\r']);
        if line.is_empty() {
            self.dispatch(events);
        } else if let Some(value) = line.strip_prefix("data:") {
            self.data
                .push(value.strip_prefix(' ').unwrap_or(value).to_owned());
        }
        // 그 밖의 줄(":" 주석, event:, id:, retry:)은 쓰지 않는다.
    }

    fn dispatch(&mut self, events: &mut Vec<String>) {
        if !self.data.is_empty() {
            events.push(std::mem::take(&mut self.data).join("\n"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_in_chunks(input: &str, size: usize) -> Vec<String> {
        let mut parser = SseParser::default();
        let mut events = Vec::new();
        for chunk in input.as_bytes().chunks(size) {
            events.extend(parser.push(chunk));
        }
        events.extend(parser.finish());
        events
    }

    #[test]
    fn korean_survives_any_chunk_size() {
        let input = ": 연결 유지\n\ndata: {\"t\":\"안녕하세요\"}\r\n\r\nevent: x\ndata:반가워요 🙂\n\ndata: [DONE]\n\n";
        let expected = ["{\"t\":\"안녕하세요\"}", "반가워요 🙂", "[DONE]"];
        for size in 1..=input.len() {
            assert_eq!(parse_in_chunks(input, size), expected, "조각 크기 {size}");
        }
    }

    #[test]
    fn joins_multi_line_data_and_flushes_unterminated_event() {
        assert_eq!(parse_in_chunks("data: a\ndata: b\n\ndata: 끝", 4), ["a\nb", "끝"]);
    }
}
