//! Reads the drawing commands of a PDF page: which images are shown at what size, and whether any text is visible.

pub type Matrix = [f64; 4];

pub fn multiply(a: Matrix, b: Matrix) -> Matrix {
    [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3]]
}

pub struct Placement {
    pub name: String,
    pub matrix: Matrix,
}

#[derive(Default)]
pub struct Content {
    pub placements: Vec<Placement>,
    pub visible_text: bool,
}

enum Operand {
    Number(f64),
    Name(String),
    Other,
}

fn is_space(c: u8) -> bool {
    matches!(c, 0 | 9 | 10 | 12 | 13 | 32)
}
fn is_delimiter(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

pub fn read(b: &[u8], start: Matrix) -> Content {
    let mut result = Content::default();
    let (mut ctm, mut mode) = (start, 0i32);
    let mut stack: Vec<(Matrix, i32)> = vec![];
    let mut op: Vec<Operand> = vec![];
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if is_space(c) {
            i += 1;
        } else if c == b'%' {
            while i < b.len() && b[i] != 10 && b[i] != 13 {
                i += 1;
            }
        } else if c == b'(' {
            let mut depth = 0;
            while i < b.len() {
                match b[i] {
                    b'\\' => i += 1,
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    _ => {}
                }
                i += 1;
                if depth == 0 {
                    break;
                }
            }
            op.push(Operand::Other);
        } else if c == b'<' && b.get(i + 1) != Some(&b'<') {
            while i < b.len() && b[i] != b'>' {
                i += 1;
            }
            i += 1;
            op.push(Operand::Other);
        } else if c == b'/' {
            let m = i;
            i += 1;
            while i < b.len() && !is_space(b[i]) && !is_delimiter(b[i]) {
                i += 1;
            }
            op.push(Operand::Name(parse_name(&b[m..i])));
        } else if is_delimiter(c) {
            i += 1;
        } else {
            let m = i;
            while i < b.len() && !is_space(b[i]) && !is_delimiter(b[i]) {
                i += 1;
            }
            let word = &b[m..i];
            if matches!(word[0], b'0'..=b'9' | b'+' | b'-' | b'.') {
                let v = std::str::from_utf8(word).ok().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                op.push(Operand::Number(v));
                continue;
            }
            match word {
                b"q" if stack.len() < 10_000 => stack.push((ctm, mode)),
                b"Q" => {
                    if let Some(t) = stack.pop() {
                        (ctm, mode) = t;
                    }
                }
                b"cm" => {
                    let n: Vec<f64> = op.iter().filter_map(|o| if let Operand::Number(v) = o { Some(*v) } else { None }).collect();
                    if n.len() >= 6 {
                        let n = &n[n.len() - 6..];
                        ctm = multiply([n[0], n[1], n[2], n[3]], ctm);
                    }
                }
                b"Tr" => {
                    if let Some(Operand::Number(v)) = op.last() {
                        mode = *v as i32;
                    }
                }
                // Modes 3 and 7 draw nothing, for example the OCR layer on top of a scan
                b"Tj" | b"TJ" | b"'" | b"\"" if mode != 3 && mode != 7 => result.visible_text = true,
                b"Do" => {
                    if let Some(Operand::Name(n)) = op.last() {
                        result.placements.push(Placement { name: n.clone(), matrix: ctm });
                    }
                }
                b"ID" => {
                    // inline image: skip to an "EI" surrounded by whitespace
                    i += 1;
                    while i + 1 < b.len() {
                        if b[i] == b'E' && b[i + 1] == b'I' && is_space(b[i - 1]) && b.get(i + 2).map_or(true, |c| is_space(*c)) {
                            i += 2;
                            break;
                        }
                        i += 1;
                    }
                }
                _ => {}
            }
            if !matches!(word, b"true" | b"false" | b"null") {
                op.clear();
            }
        }
    }
    result
}

fn parse_name(b: &[u8]) -> String {
    let mut o = vec![];
    let mut i = 0;
    while i < b.len() {
        let hex = |k: usize| b.get(k).and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'#', Some(a), Some(z)) => {
                o.push((a * 16 + z) as u8);
                i += 3;
            }
            (c, ..) => {
                o.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_and_text() {
        let i = read(b"q 2 0 0 2 0 0 cm q 100 0 0 50 1 1 cm /Im#31 Do Q /B Do Q BT 3 Tr (a\\)b(c)) Tj ET", [1., 0., 0., 1.]);
        assert_eq!(i.placements.len(), 2);
        assert_eq!((i.placements[0].name.as_str(), i.placements[0].matrix), ("/Im1", [200., 0., 0., 100.]));
        assert_eq!(i.placements[1].matrix, [2., 0., 0., 2.]);
        assert!(!i.visible_text);
        assert!(read(b"BT [(a) 3 (b)] TJ ET", [1., 0., 0., 1.]).visible_text);
    }
    #[test]
    fn inline_image_is_skipped() {
        let i = read(b"BI /W 2 /H 2 ID \x01(EI)\x02q EI Q /X Do", [1., 0., 0., 1.]);
        assert_eq!(i.placements.len(), 1);
    }
}
