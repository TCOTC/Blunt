use memchr::memchr3_iter;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct State {
    pub markers: usize,
    pub escaped: bool,
}

impl State {
    pub fn scan(mut self, input: &[u8]) -> Self {
        let mut end = 0;
        for pos in memchr3_iter(b'*', b'`', b'\\', input) {
            let escaped = pos == end && self.escaped;
            self.escaped = !escaped && input[pos] == b'\\';
            self.markers += usize::from(!escaped && !self.escaped);
            end = pos + 1;
        }
        self.escaped &= end == input.len();
        self
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Summary {
    markers: usize,
    escaped: bool,
    all_slashes: bool,
    adjustment: i8,
}

impl Summary {
    pub const EMPTY: Self = Self {
        markers: 0,
        escaped: false,
        all_slashes: true,
        adjustment: 0,
    };

    pub fn read(input: &[u8]) -> Self {
        let leading = input.iter().take_while(|&&b| b == b'\\').count();
        let odd = leading % 2 != 0;
        let clear = State {
            markers: 0,
            escaped: odd,
        }
        .scan(&input[leading..]);
        let adjustment = match input.get(leading) {
            Some(b'*' | b'`') if odd => 1,
            Some(b'*' | b'`') => -1,
            _ => 0,
        };
        Self {
            markers: clear.markers,
            escaped: clear.escaped,
            all_slashes: leading == input.len(),
            adjustment,
        }
    }

    pub fn apply(self, incoming: State) -> State {
        let adjustment = if incoming.escaped { self.adjustment } else { 0 };
        State {
            markers: incoming.markers + self.markers.strict_add_signed(isize::from(adjustment)),
            escaped: self.escaped ^ (self.all_slashes && incoming.escaped),
        }
    }

    pub fn then(self, next: Self) -> Self {
        let combined = next.apply(State {
            markers: self.markers,
            escaped: self.escaped,
        });
        let adjustment = if !self.all_slashes {
            self.adjustment
        } else if self.escaped {
            -next.adjustment
        } else {
            next.adjustment
        };
        Self {
            markers: combined.markers,
            escaped: combined.escaped,
            all_slashes: self.all_slashes && next.all_slashes,
            adjustment,
        }
    }
}

pub struct Index {
    nodes: Vec<Summary>,
    count: usize,
}

impl Index {
    pub fn build(parts: &[&[u8]]) -> Self {
        let base = parts.len().next_power_of_two();
        let mut nodes = vec![Summary::EMPTY; 2 * base];
        for (node, part) in nodes[base..].iter_mut().zip(parts) {
            *node = Summary::read(part);
        }
        for i in (1..base).rev() {
            nodes[i] = nodes[2 * i].then(nodes[2 * i + 1]);
        }
        Self {
            nodes,
            count: parts.len(),
        }
    }

    pub fn storage_bytes(&self) -> usize {
        self.nodes.capacity() * size_of::<Summary>()
    }

    pub fn replace(&mut self, part: usize, bytes: &[u8]) {
        assert!(part < self.count);
        let mut i = self.nodes.len() / 2 + part;
        let mut updated = Summary::read(bytes);
        while self.nodes[i] != updated {
            self.nodes[i] = updated;
            if i == 1 {
                break;
            }
            i /= 2;
            updated = self.nodes[2 * i].then(self.nodes[2 * i + 1]);
        }
    }

    pub fn prefix(&self, end: usize) -> State {
        assert!(end <= self.count);
        let mut state = State::default();
        let mut bit = self.nodes.len() / 2;
        let mut cursor = 1;
        while bit != 0 {
            if end & bit != 0 {
                state = self.nodes[cursor].apply(state);
                cursor += 1;
            }
            cursor *= 2;
            bit /= 2;
        }
        state
    }
}
