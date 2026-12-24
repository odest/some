/// Small frames of a video taken at a fixed interval, laid out in a grid on a few pictures. The seek
/// bar shows them while it is dragged, without seeking the video.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Storyboard {
    /// The addresses of the pictures, in order
    pub pages: Vec<String>,
    /// The size of one frame, in pixels
    pub width: u32,
    pub height: u32,
    /// How many frames there are on all pages
    pub count: u32,
    /// How much of the video each frame stands for, in milliseconds
    pub interval: u32,
    /// How many frames are side by side on a page, and how many rows of them there are
    pub columns: u32,
    pub rows: u32,
}

/// Where a frame is: on which page, and its top left corner there, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub page: usize,
    pub x: u32,
    pub y: u32,
}

impl Storyboard {
    /// The sharpest of the boards that YouTube's description holds; they cover the same frames. The
    /// address comes first, then each board: width, height, count, columns, rows, interval, the
    /// page's name, and a signature.
    pub(super) fn read(spec: &str) -> Option<Self> {
        let (address, boards) = spec.split_once('|')?;
        boards
            .split('|')
            .enumerate()
            .filter_map(|(level, board)| Self::board(address, level, board))
            .max_by_key(|board| board.width)
    }

    fn board(address: &str, level: usize, board: &str) -> Option<Self> {
        let parts: Vec<&str> = board.split('#').collect();
        let [width, height, count, columns, rows, interval] = parts
            .get(..6)?
            .iter()
            .map(|part| part.parse::<u32>().ok().filter(|number| *number > 0))
            .collect::<Option<Vec<_>>>()?
            .try_into()
            .ok()?;
        let (name, signature) = (parts.get(6)?, parts.get(7)?);
        let address = address.replace("$L", &level.to_string());
        let pages = count.div_ceil(columns * rows);
        let pages = (0..pages)
            .map(|page| {
                let name = name.replace("$M", &page.to_string());
                format!("{}&sigh={signature}", address.replace("$N", &name))
            })
            .collect();
        Some(Self {
            pages,
            width,
            height,
            count,
            interval,
            columns,
            rows,
        })
    }

    /// The size of a page, in pixels. The last one is only as large as its frames need.
    pub fn page_size(&self, page: usize) -> (u32, u32) {
        let on_page = self.columns * self.rows;
        let left = self.count.saturating_sub(page as u32 * on_page);
        let frames = left.clamp(1, on_page);
        (
            frames.min(self.columns) * self.width,
            frames.div_ceil(self.columns) * self.height,
        )
    }

    /// The frame that stands for a time in seconds, or the first or last one outside the video.
    pub fn at(&self, seconds: f64) -> Frame {
        let frame = (seconds * 1000. / f64::from(self.interval))
            .clamp(0., f64::from(self.count - 1)) as u32;
        let on_page = frame % (self.columns * self.rows);
        Frame {
            page: (frame / (self.columns * self.rows)) as usize,
            x: on_page % self.columns * self.width,
            y: on_page / self.columns * self.height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str = "https://i.ytimg.com/sb/ID/storyboard3_L$L/$N.jpg?sqp=a|48#27#100#10#10#0#default#rs$a|80#45#156#10#10#10000#M$M#rs$b|160#90#156#5#5#10000#M$M#rs$c";

    #[test]
    fn the_sharpest_board_is_read_with_its_pages() {
        let board = Storyboard::read(SPEC).unwrap();
        assert_eq!((board.width, board.height, board.pages.len()), (160, 90, 7));
        assert_eq!(
            board.pages[6],
            "https://i.ytimg.com/sb/ID/storyboard3_L2/M6.jpg?sqp=a&sigh=rs$c"
        );
        assert_eq!(board.page_size(0), (800, 450));
        // 156 frames leave six for the seventh page.
        assert_eq!(board.page_size(6), (800, 180));
        assert_eq!(
            Storyboard {
                count: 153,
                ..board
            }
            .page_size(6),
            (480, 90)
        );
    }

    #[test]
    fn a_time_maps_to_its_frame() {
        let board = Storyboard::read(SPEC).unwrap();
        let at = |seconds| {
            let Frame { page, x, y } = board.at(seconds);
            (page, x, y)
        };
        assert_eq!(at(0.), (0, 0, 0));
        // Frame 7: second row, third column.
        assert_eq!(at(79.999), (0, 320, 90));
        // Frame 26: second frame of the second page.
        assert_eq!(at(260.), (1, 160, 0));
        // Outside the video, the first and the last: frame 155 is the sixth of the seventh page.
        assert_eq!(at(-5.), (0, 0, 0));
        assert_eq!(at(10_000.), (6, 0, 90));
    }

    #[test]
    fn columns_and_rows_are_counted_separately() {
        let board = Storyboard::read("a|10#10#6#3#2#1000#M$M#s").unwrap();
        assert_eq!(
            board.at(4.),
            Frame {
                page: 0,
                x: 10,
                y: 10
            }
        );
    }

    #[test]
    fn a_board_that_cant_be_read_is_none() {
        assert_eq!(Storyboard::read("https://a/M$M.jpg?rs=b#159#90#3#3"), None);
        assert_eq!(Storyboard::read("a|0#0#0#0#0#0#M$M#s"), None);
    }
}
