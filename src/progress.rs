pub struct Progress {
    pub bytes: u64,
    pub speed: f64,
    pub finished: bool,
    pub exact: u64,
    estimate: u64,
    fragment: u64,
    count: u64,
}

pub fn parse(line: &str) -> Option<Progress> {
    let mut fields = line.strip_prefix("YTDL_PROGRESS ")?.split_whitespace();
    let finished = fields.next()? == "finished";
    let bytes = fields.next()?.parse().ok()?;
    let mut number = || {
        let field = fields.next().unwrap_or("");
        field.parse::<u64>().unwrap_or_else(|_| field.parse::<f64>().unwrap_or_default().round() as u64)
    };
    Some(Progress {
        bytes,
        finished,
        exact: number(),
        estimate: number(),
        fragment: number(),
        count: number(),
        speed: fields.next()?.parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or_default(),
    })
}

impl Progress {
    pub fn total(&self, hint: u64) -> u64 {
        if self.finished {
            return self.bytes;
        }
        if self.exact > 0 {
            return self.exact;
        }
        // A fragment's initial estimate can be just the bytes already received.
        if hint > self.bytes {
            return hint;
        }
        if self.estimate > self.bytes {
            return self.estimate;
        }
        if self.fragment > 0 && self.fragment < self.count {
            return (self.bytes as f64 * self.count as f64 / self.fragment as f64) as u64;
        }
        0
    }
}

#[test]
fn fragmented_download() {
    let first = parse("YTDL_PROGRESS downloading 4096 NA 4096 1 100 2048.5").unwrap();
    assert_eq!(first.total(500000), 500000);
    assert_eq!(first.total(0), 409600);
    let later = parse("YTDL_PROGRESS downloading 250000 520000 NA NA NA 1000").unwrap();
    assert_eq!(later.total(500000), 520000);
    let end = parse("YTDL_PROGRESS finished 520000 NA NA NA NA NA").unwrap();
    assert_eq!(end.total(500000), 520000);
}
