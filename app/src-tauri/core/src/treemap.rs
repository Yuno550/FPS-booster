//! The Storage Map's layout: a squarified treemap, written for TweakHawk
//! (MIT). It only does math. The folder sizes come from a read-only scan on
//! the Windows side; nothing here touches a disk.
//!
//! A treemap draws each folder as a box whose area is its share of the
//! whole. "Squarified" means the boxes are laid out in rows along the
//! shorter side of the space that's left, and a row only takes one more box
//! while that keeps its boxes closer to squares. Long thin slivers are hard
//! to point at and hard to compare, so near-squares read better.
//!
//! The idea comes from the paper "Squarified Treemaps" by Mark Bruls, Kees
//! Huizing and Jarke van Wijk (2000). This file is written from that
//! description, not from anyone's code.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Which kind of folder a box is, for its color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
pub enum Category {
    /// Steam, Epic, Xbox app and other game libraries.
    Games,
    /// Temp files and caches that apps rebuild.
    Caches,
    /// Downloads, videos, pictures and music.
    Media,
    /// Windows, programs and everything else.
    System,
}

/// One box, in parts of the whole space: `x`, `y`, `w` and `h` run from 0
/// to 1, so the UI can draw them at any size. `share` is the percent of
/// the total. `index` is the item's place in the list given to `layout`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Tile {
    pub index: usize,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub share: f64,
}

/// A space still to fill.
#[derive(Debug, Clone, Copy)]
struct Space {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// The worst (largest) side ratio in a row of areas laid along a side of
/// length `side`. 1.0 is a perfect square.
fn worst(row: &[f64], side: f64) -> f64 {
    let sum: f64 = row.iter().sum();
    if sum <= 0.0 || side <= 0.0 {
        return f64::INFINITY;
    }
    let max = row.iter().copied().fold(0.0_f64, f64::max);
    let min = row.iter().copied().fold(f64::INFINITY, f64::min);
    let s2 = side * side;
    let sum2 = sum * sum;
    f64::max(s2 * max / sum2, sum2 / (s2 * min))
}

/// Lays out `sizes` in a `width` by `height` space and gives back one tile
/// per size above zero, biggest first. The aspect ratio matters: a squarified
/// layout for a wide panel differs from one for a tall one. Tiles come back
/// in parts of the space (0 to 1), so they don't depend on pixels.
pub fn layout(sizes: &[u64], width: f64, height: f64) -> Vec<Tile> {
    if !(width.is_finite() && height.is_finite()) || width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    let total: u64 = sizes.iter().fold(0u64, |a, b| a.saturating_add(*b));
    if total == 0 {
        return Vec::new();
    }
    let mut order: Vec<usize> = (0..sizes.len()).filter(|&i| sizes[i] > 0).collect();
    // Biggest first; equal sizes keep their order so the layout is stable.
    order.sort_by(|&a, &b| sizes[b].cmp(&sizes[a]).then(a.cmp(&b)));

    // Areas in the space's own units, so they add up to width * height.
    let scale = width * height / total as f64;
    let areas: Vec<f64> = order.iter().map(|&i| sizes[i] as f64 * scale).collect();

    let mut tiles = Vec::with_capacity(order.len());
    let mut space = Space { x: 0.0, y: 0.0, w: width, h: height };
    let mut start = 0;
    while start < areas.len() {
        let side = space.w.min(space.h);
        let mut end = start + 1;
        while end < areas.len() && worst(&areas[start..=end], side) <= worst(&areas[start..end], side) {
            end += 1;
        }
        let row = &areas[start..end];
        let row_sum: f64 = row.iter().sum();
        let last_row = end == areas.len();
        if space.w >= space.h {
            // A column on the left, as tall as the space.
            let col_w = if last_row { space.w } else { (row_sum / space.h).min(space.w) };
            let mut y = space.y;
            for (k, a) in row.iter().enumerate() {
                let h = if k + 1 == row.len() { space.y + space.h - y } else { a / col_w };
                tiles.push((order[start + k], space.x, y, col_w, h));
                y += h;
            }
            space.x += col_w;
            space.w -= col_w;
        } else {
            // A row along the top, as wide as the space.
            let row_h = if last_row { space.h } else { (row_sum / space.w).min(space.h) };
            let mut x = space.x;
            for (k, a) in row.iter().enumerate() {
                let w = if k + 1 == row.len() { space.x + space.w - x } else { a / row_h };
                tiles.push((order[start + k], x, space.y, w, row_h));
                x += w;
            }
            space.y += row_h;
            space.h -= row_h;
        }
        start = end;
    }

    tiles
        .into_iter()
        .map(|(index, x, y, w, h)| Tile {
            index,
            x: clamp01(x / width),
            y: clamp01(y / height),
            w: clamp01(w / width),
            h: clamp01(h / height),
            share: share(sizes[index], total),
        })
        .collect()
}

fn clamp01(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// `part` as a percent of `total`, to one decimal. 0 when total is 0.
pub fn share(part: u64, total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    (part as f64 * 1000.0 / total as f64).round() / 10.0
}

/// Keeps the `keep` biggest entries and adds up the rest into one number,
/// for the "Everything else" box. Biggest first. Zero-size entries are
/// dropped.
pub fn top_with_rest<T: Clone>(entries: &[(T, u64)], keep: usize) -> (Vec<(T, u64)>, u64) {
    let mut sorted: Vec<&(T, u64)> = entries.iter().filter(|e| e.1 > 0).collect();
    sorted.sort_by_key(|e| std::cmp::Reverse(e.1));
    let kept = sorted.iter().take(keep).map(|e| (*e).clone()).collect();
    let rest = sorted.iter().skip(keep).fold(0u64, |a, e| a.saturating_add(e.1));
    (kept, rest)
}

/// Path pieces that mean a game library.
const GAME_PARTS: &[&str] = &[
    "steamapps",
    "steamlibrary",
    "epic games",
    "xboxgames",
    "windowsapps",
    "riot games",
    "battle.net",
    "ea games",
    "gog games",
    "gog galaxy",
    "ubisoft game launcher",
    "rockstar games",
    "games",
];

/// Path pieces that mean temp files or a cache an app rebuilds.
const CACHE_PARTS: &[&str] = &[
    "temp",
    "tmp",
    "cache",
    "caches",
    "cache2",
    "htmlcache",
    "code cache",
    "gpucache",
    "shadercache",
    "dxcache",
    "glcache",
    "nv_cache",
    "d3dscache",
    "crashdumps",
    "$recycle.bin",
    "inetcache",
];

/// Path pieces that mean downloads or media.
const MEDIA_PARTS: &[&str] = &["downloads", "videos", "pictures", "music", "movies", "captures", "recordings", "obs"];

/// The category of a folder from its full path, like
/// `C:\Users\Sam\AppData\Local\Temp`. The deepest piece that means
/// something wins, so `D:\Games\Downloads` counts as media and
/// `C:\Program Files (x86)\Steam\steamapps\shadercache` as a cache. Any case.
pub fn category(path: &str) -> Category {
    let lower = path.to_lowercase();
    let mut found = Category::System;
    for part in lower.split(['\\', '/']).filter(|p| !p.is_empty()) {
        if CACHE_PARTS.contains(&part) {
            found = Category::Caches;
        } else if MEDIA_PARTS.contains(&part) {
            found = Category::Media;
        } else if GAME_PARTS.contains(&part) {
            found = Category::Games;
        }
    }
    found
}

// ---------------------------------------------------------------------------
// The scanned folder tree and what the Storage Map shows for one folder
// ---------------------------------------------------------------------------

/// One file or folder the scan measured. Paths stay on the Windows side:
/// the UI only ever sees names and ids, and sends ids back.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub name: String,
    pub bytes: u64,
    pub is_dir: bool,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// The folder's own contents are listed. False for a folder past the
    /// scan's depth: its size is known, its parts aren't yet.
    pub listed: bool,
    /// Small items the scan added into this folder's size without keeping
    /// a node for each, so the tree stays small. They show in "Everything
    /// else".
    pub folded: usize,
}

/// The scan's result: node 0 is the drive itself.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tree {
    pub nodes: Vec<Node>,
}

impl Tree {
    /// A tree with only the root.
    pub fn new(root: &str) -> Tree {
        Tree { nodes: vec![Node { name: root.to_string(), bytes: 0, is_dir: true, parent: None, children: Vec::new(), listed: false, folded: 0 }] }
    }

    /// Adds a child under `parent` and gives back its id.
    pub fn add(&mut self, parent: usize, name: &str, bytes: u64, is_dir: bool) -> usize {
        let id = self.nodes.len();
        self.nodes.push(Node { name: name.to_string(), bytes, is_dir, parent: Some(parent), children: Vec::new(), listed: false, folded: 0 });
        if let Some(p) = self.nodes.get_mut(parent) {
            p.children.push(id);
        }
        id
    }

    /// The names from the drive down to `id`, for the breadcrumb bar and
    /// for building the path on the Windows side.
    pub fn trail(&self, id: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut at = Some(id);
        while let Some(i) = at {
            if i >= self.nodes.len() || out.contains(&i) || out.len() > 4096 {
                break;
            }
            out.push(i);
            at = self.nodes[i].parent;
        }
        out.reverse();
        out
    }
}

/// One step of the breadcrumb bar.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Crumb {
    pub id: usize,
    pub name: String,
}

/// One row of the ranked list, and one box of the map.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Entry {
    /// None for "Everything else", the small items added up.
    pub id: Option<usize>,
    pub name: String,
    pub bytes: u64,
    pub share: f64,
    pub category: Category,
    pub is_dir: bool,
    /// How many small items "Everything else" holds.
    pub rest_count: usize,
    pub tile: Option<Tile>,
}

/// What the Storage Map shows for one folder.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct View {
    pub id: usize,
    pub crumbs: Vec<Crumb>,
    pub bytes: u64,
    pub entries: Vec<Entry>,
    /// The folder's parts haven't been read yet (it's past the scan's
    /// depth), so the UI asks for a closer look.
    pub needs_scan: bool,
}

/// How many boxes the map shows at most before the rest are added up.
pub const MAP_KEEP: usize = 30;

/// The view of folder `id`: its biggest parts, ranked, each with its box
/// on a `width` by `height` map, plus "Everything else". `path_of` turns a
/// trail of names into a path for the category rules. None for a bad id or
/// a file.
pub fn view(tree: &Tree, id: usize, width: f64, height: f64, path_of: impl Fn(&[&str]) -> String) -> Option<View> {
    let node = tree.nodes.get(id)?;
    if !node.is_dir {
        return None;
    }
    let trail = tree.trail(id);
    let names: Vec<&str> = trail.iter().map(|&i| tree.nodes[i].name.as_str()).collect();
    let crumbs = trail.iter().map(|&i| Crumb { id: i, name: tree.nodes[i].name.clone() }).collect();
    let parts: Vec<(usize, u64)> = node.children.iter().filter_map(|&c| tree.nodes.get(c).map(|n| (c, n.bytes))).collect();
    let (kept, _) = top_with_rest(&parts, MAP_KEEP);
    let kept_sum = kept.iter().fold(0u64, |a, k| a.saturating_add(k.1));
    // The folder's own size, so items folded away during the scan count
    // too. Never less than what's shown.
    let total = node.bytes.max(kept_sum);
    let rest = if node.listed { total - kept_sum } else { 0 };
    let rest_count = parts.iter().filter(|p| p.1 > 0).count().saturating_sub(kept.len()) + node.folded;
    let mut entries: Vec<Entry> = kept
        .iter()
        .map(|&(c, bytes)| {
            let n = &tree.nodes[c];
            let mut path = names.clone();
            path.push(n.name.as_str());
            Entry {
                id: Some(c),
                name: n.name.clone(),
                bytes,
                share: share(bytes, total),
                category: category(&path_of(&path)),
                is_dir: n.is_dir,
                rest_count: 0,
                tile: None,
            }
        })
        .collect();
    if rest > 0 {
        entries.push(Entry {
            id: None,
            name: String::new(),
            bytes: rest,
            share: share(rest, total),
            category: category(&path_of(&names)),
            is_dir: false,
            rest_count,
            tile: None,
        });
    }
    let sizes: Vec<u64> = entries.iter().map(|e| e.bytes).collect();
    for t in layout(&sizes, width, height) {
        entries[t.index].tile = Some(t);
    }
    Some(View { id, crumbs, bytes: node.bytes, entries, needs_scan: !node.listed })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(t: &Tile) -> f64 {
        t.w * t.h
    }

    fn ratio(t: &Tile, width: f64, height: f64) -> f64 {
        let (w, h) = (t.w * width, t.h * height);
        f64::max(w / h, h / w)
    }

    #[test]
    fn areas_match_shares_and_fill_the_space() {
        let sizes = [600, 600, 400, 400, 300, 200, 100];
        let tiles = layout(&sizes, 600.0, 400.0);
        assert_eq!(tiles.len(), sizes.len());
        let total: u64 = sizes.iter().sum();
        let mut sum = 0.0;
        for t in &tiles {
            let want = sizes[t.index] as f64 / total as f64;
            assert!((area(t) - want).abs() < 1e-9, "tile {} area {} want {}", t.index, area(t), want);
            assert!(t.x >= 0.0 && t.y >= 0.0 && t.x + t.w <= 1.0 + 1e-9 && t.y + t.h <= 1.0 + 1e-9);
            sum += area(t);
        }
        assert!((sum - 1.0).abs() < 1e-9);
    }

    #[test]
    fn tiles_never_overlap() {
        let sizes = [50, 40, 30, 30, 20, 9, 7, 5, 3, 1];
        let tiles = layout(&sizes, 800.0, 500.0);
        for (i, a) in tiles.iter().enumerate() {
            for b in tiles.iter().skip(i + 1) {
                let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                assert!(ox <= 1e-9 || oy <= 1e-9, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn the_paper_example_stays_close_to_square() {
        // The paper's example: 6, 6, 4, 3, 2, 2, 1 in a 6 by 4 space.
        let sizes = [6, 6, 4, 3, 2, 2, 1];
        let tiles = layout(&sizes, 6.0, 4.0);
        let worst = tiles.iter().map(|t| ratio(t, 6.0, 4.0)).fold(0.0, f64::max);
        assert!(worst < 3.0, "worst side ratio {worst}");
        // The two biggest share the first column, side by side down it.
        assert_eq!(tiles[0].index, 0);
        assert_eq!(tiles[1].index, 1);
        assert!((tiles[0].x - 0.0).abs() < 1e-9 && (tiles[1].x - 0.0).abs() < 1e-9);
    }

    #[test]
    fn biggest_first_with_original_indexes_and_shares() {
        let sizes = [10, 0, 30, 60];
        let tiles = layout(&sizes, 100.0, 100.0);
        assert_eq!(tiles.iter().map(|t| t.index).collect::<Vec<_>>(), vec![3, 2, 0], "zero sizes drop out");
        assert_eq!(tiles[0].share, 60.0);
        assert_eq!(tiles[2].share, 10.0);
    }

    #[test]
    fn odd_inputs_give_nothing() {
        assert!(layout(&[], 100.0, 100.0).is_empty());
        assert!(layout(&[0, 0], 100.0, 100.0).is_empty());
        assert!(layout(&[5], 0.0, 100.0).is_empty());
        assert!(layout(&[5], f64::NAN, 100.0).is_empty());
        let one = layout(&[5], 300.0, 100.0);
        assert_eq!(one.len(), 1);
        assert_eq!((one[0].x, one[0].y, one[0].w, one[0].h, one[0].share), (0.0, 0.0, 1.0, 1.0, 100.0));
    }

    #[test]
    fn huge_sizes_dont_overflow() {
        let tiles = layout(&[u64::MAX, u64::MAX, 1], 10.0, 10.0);
        assert_eq!(tiles.len(), 3);
        assert!(tiles.iter().all(|t| t.w.is_finite() && t.h.is_finite()));
    }

    #[test]
    fn many_equal_tiles_in_a_tall_space() {
        let sizes = vec![1u64; 40];
        let tiles = layout(&sizes, 200.0, 900.0);
        assert_eq!(tiles.len(), 40);
        let sum: f64 = tiles.iter().map(area).sum();
        assert!((sum - 1.0).abs() < 1e-9);
        let worst = tiles.iter().map(|t| ratio(t, 200.0, 900.0)).fold(0.0, f64::max);
        assert!(worst < 3.0, "worst side ratio {worst}");
    }

    #[test]
    fn rest_adds_up_the_small_ones() {
        let entries = vec![("a", 5u64), ("b", 50), ("c", 0), ("d", 20), ("e", 1)];
        let (kept, rest) = top_with_rest(&entries, 2);
        assert_eq!(kept, vec![("b", 50), ("d", 20)]);
        assert_eq!(rest, 6);
        assert_eq!(top_with_rest(&entries, 10).1, 0);
    }

    #[test]
    fn categories_from_paths() {
        assert_eq!(category(r"C:\Program Files (x86)\Steam\steamapps\common"), Category::Games);
        assert_eq!(category(r"D:\SteamLibrary"), Category::Games);
        assert_eq!(category(r"C:\XboxGames\Halo"), Category::Games);
        assert_eq!(category(r"C:\Users\Sam\AppData\Local\Temp"), Category::Caches);
        assert_eq!(category(r"C:\Program Files (x86)\Steam\steamapps\shadercache"), Category::Caches);
        assert_eq!(category(r"C:\Users\Sam\AppData\Local\NVIDIA\DXCache"), Category::Caches);
        assert_eq!(category(r"C:\Users\Sam\Downloads"), Category::Media);
        assert_eq!(category(r"C:\Users\Sam\Videos\Captures"), Category::Media);
        assert_eq!(category(r"C:\Windows\System32"), Category::System);
        assert_eq!(category(r"C:\Users\Sam\Documents"), Category::System);
        assert_eq!(category("C:"), Category::System);
        assert_eq!(category(r"D:\GAMES\downloads"), Category::Media, "deepest piece wins, any case");
    }

    fn sample_tree() -> Tree {
        let mut t = Tree::new("C:");
        let users = t.add(0, "Users", 0, true);
        let games = t.add(0, "Games", 500, true);
        let page = t.add(0, "pagefile.sys", 100, false);
        let dl = t.add(users, "Downloads", 200, true);
        t.nodes[users].bytes = 200;
        t.nodes[0].bytes = 800;
        t.nodes[0].listed = true;
        t.nodes[users].listed = true;
        let _ = (games, page, dl);
        t
    }

    fn join(names: &[&str]) -> String {
        names.join("\\")
    }

    #[test]
    fn a_folder_view_ranks_and_lays_out() {
        let t = sample_tree();
        let v = view(&t, 0, 1000.0, 625.0, join).unwrap();
        assert_eq!(v.crumbs, vec![Crumb { id: 0, name: "C:".into() }]);
        assert_eq!(v.entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), vec!["Games", "Users", "pagefile.sys"]);
        assert_eq!(v.entries[0].category, Category::Games);
        assert_eq!(v.entries[0].share, 62.5);
        assert!(v.entries.iter().all(|e| e.tile.is_some()));
        assert!(!v.needs_scan);
        let users = view(&t, 1, 1000.0, 625.0, join).unwrap();
        assert_eq!(users.crumbs.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), vec!["C:", "Users"]);
        assert_eq!(users.entries[0].category, Category::Media, "C:\\Users\\Downloads");
        let dl = view(&t, 4, 1000.0, 625.0, join).unwrap();
        assert!(dl.needs_scan, "not listed yet");
        assert!(dl.entries.is_empty());
    }

    #[test]
    fn files_and_bad_ids_have_no_view() {
        let t = sample_tree();
        assert!(view(&t, 3, 10.0, 10.0, join).is_none(), "a file");
        assert!(view(&t, 99, 10.0, 10.0, join).is_none());
    }

    #[test]
    fn small_items_add_up_into_everything_else() {
        let mut t = Tree::new("D:");
        for i in 0..(MAP_KEEP + 5) {
            t.add(0, &format!("f{i}"), 100 + i as u64, false);
        }
        t.nodes[0].listed = true;
        t.nodes[0].bytes = t.nodes.iter().skip(1).map(|n| n.bytes).sum();
        let v = view(&t, 0, 1000.0, 625.0, join).unwrap();
        assert_eq!(v.entries.len(), MAP_KEEP + 1);
        let rest = v.entries.last().unwrap();
        assert_eq!((rest.id, rest.rest_count), (None, 5));
        assert_eq!(rest.bytes, 100 + 101 + 102 + 103 + 104);
        let sum: f64 = v.entries.iter().map(|e| e.share).sum();
        assert!((sum - 100.0).abs() < 1.0);
    }

    #[test]
    fn folded_items_count_in_everything_else() {
        let mut t = sample_tree();
        t.nodes[0].bytes = 1000;
        t.nodes[0].folded = 7;
        let v = view(&t, 0, 1000.0, 625.0, join).unwrap();
        let rest = v.entries.last().unwrap();
        assert_eq!((rest.id, rest.bytes, rest.rest_count), (None, 200, 7));
        assert_eq!(v.entries[0].share, 50.0, "shares are of the folder's whole size");
    }

    #[test]
    fn a_broken_parent_chain_cant_loop() {
        let mut t = sample_tree();
        t.nodes[0].parent = Some(1);
        let trail = t.trail(1);
        assert_eq!(trail, vec![0, 1]);
    }

    #[test]
    fn share_rounds_to_one_decimal() {
        assert_eq!(share(1, 3), 33.3);
        assert_eq!(share(0, 0), 0.0);
        assert_eq!(share(5, 5), 100.0);
    }
}
