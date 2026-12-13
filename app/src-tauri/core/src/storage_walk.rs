//! How the Storage Map's scan walks a drive and keeps the tree small. The
//! Windows side only lists one folder at a time (platform/windows/
//! storage_scan.rs); everything about what to keep is decided here, so it
//! can be tested without a drive.
//!
//! The scan only reads. It never opens a file, only lists folders.
//!
//! - Every folder is added up all the way down, so sizes are right.
//! - Only the top levels keep a node for each part ([`MAX_DEPTH`]), and
//!   only the biggest parts of each folder ([`KEEP_PER_FOLDER`]). The rest
//!   are added into the folder's size and counted in `folded`.
//! - The scan stops when the [`Lister`] says so (cancel, or its time is up).
//!   What it found until then stays, marked as partial.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::treemap::Tree;

/// Folder levels below the drive that keep a node for each part. Deeper
/// folders still count in their parent's size; "Look closer" reads one.
pub const MAX_DEPTH: usize = 6;

/// Parts kept per folder, biggest first. The rest are added up.
pub const KEEP_PER_FOLDER: usize = 60;

/// At most this many nodes in all, so a drive with millions of small
/// folders can't fill the memory. Past it, folders are only added up.
pub const MAX_NODES: usize = 200_000;

/// How long a whole-drive scan may run before it stops with what it has.
pub const SCAN_SECONDS: u64 = 90;

/// How long "Look closer" on one folder may run.
pub const CLOSER_SECONDS: u64 = 30;

/// What a listing found: a file and its size, or a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    File { name: String, bytes: u64 },
    Folder { name: String },
}

/// Lists one folder for the scan.
pub trait Lister {
    /// The folder's files and folders. `names` is the path below where the
    /// scan started. Links, junctions, cloud-only files and anything the
    /// Windows side won't follow are left out there. None when Windows
    /// won't let it be read.
    fn list(&mut self, names: &[String]) -> Option<Vec<Item>>;
    /// True once the scan has to stop: cancelled, or out of time.
    fn stop(&mut self) -> bool;
}

/// How the scan went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Walked {
    /// Folders listed.
    pub folders: u64,
    /// Files counted.
    pub files: u64,
    /// Folders Windows wouldn't let it read.
    pub denied: u64,
    /// It stopped before the end.
    pub partial: bool,
}

/// What the Storage Map shows while a scan runs and after it ends.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct ScanProgress {
    /// Like "C:", or empty before the first scan.
    pub drive: String,
    pub running: bool,
    /// A finished (or stopped) scan's map can be shown.
    pub done: bool,
    /// You pressed Stop.
    pub cancelled: bool,
    /// It stopped before the end (time ran out or you pressed Stop), so
    /// the sizes are what it found until then.
    pub partial: bool,
    /// Files and folders looked at so far.
    pub items: u64,
    pub seconds: u64,
    /// Folders Windows wouldn't let it read (they count as empty).
    pub denied: u64,
    pub error: Option<String>,
}

/// Scans the folder `id` of `tree` (already in the tree, with no parts yet)
/// and keeps its parts as nodes for `levels` levels. Gives back the
/// folder's size. `names` is the path below where the scan started.
pub fn walk(tree: &mut Tree, id: usize, names: &mut Vec<String>, levels: usize, lister: &mut impl Lister, w: &mut Walked) -> u64 {
    if levels == 0 || tree.nodes.len() >= MAX_NODES {
        let (bytes, _) = add_up(names, lister, w);
        set_size(tree, id, bytes, false, 0);
        return bytes;
    }
    if lister.stop() {
        w.partial = true;
        set_size(tree, id, 0, false, 0);
        return 0;
    }
    let Some(items) = lister.list(names) else {
        w.denied += 1;
        set_size(tree, id, 0, true, 0);
        return 0;
    };
    w.folders += 1;
    // Files first: they need no walk, and only the biggest become nodes.
    let mut parts: Vec<(String, u64, bool)> = Vec::new();
    let mut folders: Vec<String> = Vec::new();
    for item in items {
        match item {
            Item::File { name, bytes } => {
                w.files += 1;
                parts.push((name, bytes, false));
            }
            Item::Folder { name } => folders.push(name),
        }
    }
    // Each folder gets a node and its own walk. Folders that end up too
    // small to keep are taken out again below.
    let mut kids: Vec<(usize, u64)> = Vec::new();
    for name in folders {
        let child = tree.add(id, &name, 0, true);
        names.push(name);
        let bytes = walk(tree, child, names, levels - 1, lister, w);
        names.pop();
        kids.push((child, bytes));
        if w.partial {
            break;
        }
    }
    // Keep the biggest parts, files and folders together.
    let mut all: Vec<(Option<usize>, String, u64, bool)> = kids.iter().map(|&(c, b)| (Some(c), String::new(), b, true)).collect();
    all.extend(parts.into_iter().map(|(n, b, d)| (None, n, b, d)));
    all.sort_by_key(|a| std::cmp::Reverse(a.2));
    let total = all.iter().fold(0u64, |a, p| a.saturating_add(p.2));
    let keep: Vec<_> = all.iter().filter(|p| p.2 > 0).take(KEEP_PER_FOLDER).cloned().collect();
    let folded = all.len() - keep.len();
    let kept_folders: Vec<usize> = keep.iter().filter_map(|p| p.0).collect();
    if let Some(node) = tree.nodes.get_mut(id) {
        node.children.retain(|c| kept_folders.contains(c));
    }
    for (_, name, bytes, is_dir) in keep.iter().filter(|p| p.0.is_none()) {
        tree.add(id, name, *bytes, *is_dir);
    }
    // Biggest first, so the tree reads in order.
    let mut order: Vec<(usize, u64)> = tree.nodes[id].children.iter().map(|&c| (c, tree.nodes[c].bytes)).collect();
    order.sort_by_key(|o| std::cmp::Reverse(o.1));
    tree.nodes[id].children = order.into_iter().map(|o| o.0).collect();
    set_size(tree, id, total, true, folded);
    total
}

fn set_size(tree: &mut Tree, id: usize, bytes: u64, listed: bool, folded: usize) {
    if let Some(n) = tree.nodes.get_mut(id) {
        n.bytes = bytes;
        n.listed = listed;
        n.folded = folded;
    }
}

/// Adds up a folder and everything under it without keeping nodes. A
/// list of folders still to read, not recursion, so a very deep folder
/// can't run out of stack. Gives back the size and whether it got to the end.
fn add_up(names: &[String], lister: &mut impl Lister, w: &mut Walked) -> (u64, bool) {
    let mut todo: Vec<Vec<String>> = vec![names.to_vec()];
    let mut bytes = 0u64;
    while let Some(path) = todo.pop() {
        if lister.stop() {
            w.partial = true;
            return (bytes, false);
        }
        let Some(items) = lister.list(&path) else {
            w.denied += 1;
            continue;
        };
        w.folders += 1;
        for item in items {
            match item {
                Item::File { bytes: b, .. } => {
                    w.files += 1;
                    bytes = bytes.saturating_add(b);
                }
                Item::Folder { name } => {
                    let mut next = path.clone();
                    next.push(name);
                    todo.push(next);
                }
            }
        }
    }
    (bytes, true)
}

/// A whole scan from the drive's root, with the tree tidied at the end.
pub fn scan_drive(root: &str, lister: &mut impl Lister) -> (Tree, Walked) {
    let mut tree = Tree::new(root);
    let mut w = Walked::default();
    walk(&mut tree, 0, &mut Vec::new(), MAX_DEPTH, lister, &mut w);
    (compact(&tree), w)
}

/// A closer look at one folder past the first scan's depth: a tree of its
/// own, rooted at that folder, to [`graft`] in.
pub fn scan_folder(name: &str, names: &[String], lister: &mut impl Lister) -> (Tree, Walked) {
    let mut tree = Tree::new(name);
    let mut w = Walked::default();
    let mut path = names.to_vec();
    walk(&mut tree, 0, &mut path, MAX_DEPTH, lister, &mut w);
    (compact(&tree), w)
}

/// The same tree without the nodes a folder let go of (folders too small
/// to keep), with the ids renumbered.
pub fn compact(tree: &Tree) -> Tree {
    if tree.nodes.is_empty() {
        return Tree::default();
    }
    let mut out = Tree { nodes: Vec::with_capacity(tree.nodes.len()) };
    let mut root = tree.nodes[0].clone();
    root.children.clear();
    root.parent = None;
    out.nodes.push(root);
    // (old id, new id), breadth first.
    let mut queue = std::collections::VecDeque::from([(0usize, 0usize)]);
    while let Some((old, new)) = queue.pop_front() {
        for &c in &tree.nodes[old].children {
            let Some(n) = tree.nodes.get(c) else { continue };
            let id = out.nodes.len();
            let mut copy = n.clone();
            copy.children.clear();
            copy.parent = Some(new);
            out.nodes.push(copy);
            out.nodes[new].children.push(id);
            queue.push_back((c, id));
            if out.nodes.len() > MAX_NODES * 2 {
                return out;
            }
        }
    }
    out
}

/// Puts a closer look (`sub`, from [`scan_folder`]) in place of folder
/// `at`'s parts, and moves the size difference up through its parents.
/// False when `at` isn't a folder.
pub fn graft(tree: &mut Tree, at: usize, sub: &Tree) -> bool {
    let Some(node) = tree.nodes.get(at) else { return false };
    if !node.is_dir || sub.nodes.is_empty() {
        return false;
    }
    let was = node.bytes;
    let now = sub.nodes[0].bytes;
    // Old parts stay in the list but nothing points at them any more.
    tree.nodes[at].children.clear();
    tree.nodes[at].bytes = now;
    tree.nodes[at].listed = sub.nodes[0].listed;
    tree.nodes[at].folded = sub.nodes[0].folded;
    let mut queue = std::collections::VecDeque::from([(0usize, at)]);
    while let Some((old, new)) = queue.pop_front() {
        for &c in &sub.nodes[old].children {
            let n = &sub.nodes[c];
            let id = tree.add(new, &n.name, n.bytes, n.is_dir);
            tree.nodes[id].listed = n.listed;
            tree.nodes[id].folded = n.folded;
            queue.push_back((c, id));
        }
    }
    // The parents' sizes move by the difference.
    let trail = tree.trail(at);
    for &p in trail.iter().rev().skip(1) {
        let b = tree.nodes[p].bytes;
        tree.nodes[p].bytes = if now >= was { b.saturating_add(now - was) } else { b.saturating_sub(was - now) };
    }
    true
}

/// The path of a node for Windows: "C:" and the names, joined with "\".
pub fn path(tree: &Tree, id: usize) -> Option<String> {
    tree.nodes.get(id)?;
    let names: Vec<&str> = tree.trail(id).iter().map(|&i| tree.nodes[i].name.as_str()).collect();
    Some(join(&names))
}

/// Joins a drive and names with "\": ["C:", "Games"] is "C:\Games".
pub fn join(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [root] => format!("{root}\\"),
        _ => names.join("\\"),
    }
}

/// The names below the root, for a [`Lister`].
pub fn names_below_root(tree: &Tree, id: usize) -> Vec<String> {
    tree.trail(id).iter().skip(1).map(|&i| tree.nodes[i].name.clone()).collect()
}

/// A plain "X:" drive, upper case, or None.
pub fn drive_letter(text: &str) -> Option<String> {
    let t = text.trim().trim_end_matches('\\');
    let b = t.as_bytes();
    (b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':').then(|| t.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A pretend drive: folder path to its items.
    struct Fake {
        folders: HashMap<String, Vec<Item>>,
        stop_after: Option<usize>,
        calls: usize,
    }

    impl Fake {
        fn new() -> Fake {
            Fake { folders: HashMap::new(), stop_after: None, calls: 0 }
        }
        fn folder(&mut self, path: &str, items: Vec<Item>) {
            self.folders.insert(path.to_string(), items);
        }
    }

    impl Lister for Fake {
        fn list(&mut self, names: &[String]) -> Option<Vec<Item>> {
            self.calls += 1;
            self.folders.get(&names.join("/")).cloned()
        }
        fn stop(&mut self) -> bool {
            self.stop_after.is_some_and(|n| self.calls >= n)
        }
    }

    fn file(n: &str, b: u64) -> Item {
        Item::File { name: n.into(), bytes: b }
    }
    fn dir(n: &str) -> Item {
        Item::Folder { name: n.into() }
    }

    fn sample() -> Fake {
        let mut f = Fake::new();
        f.folder("", vec![dir("Games"), dir("Windows"), file("pagefile.sys", 8_000)]);
        f.folder("Games", vec![dir("Big"), file("setup.exe", 500)]);
        f.folder("Games/Big", vec![file("data.pak", 40_000)]);
        f.folder("Windows", vec![file("a.dll", 100), file("b.dll", 200)]);
        f
    }

    #[test]
    fn sizes_add_up_all_the_way_down() {
        let mut f = sample();
        let (tree, w) = scan_drive("C:", &mut f);
        assert_eq!(tree.nodes[0].bytes, 48_800);
        assert!(!w.partial);
        assert_eq!(w.files, 5);
        let games = tree.nodes.iter().position(|n| n.name == "Games").unwrap();
        assert_eq!(tree.nodes[games].bytes, 40_500);
        assert!(tree.nodes[games].listed);
        // Biggest first.
        let first = tree.nodes[0].children[0];
        assert_eq!(tree.nodes[first].name, "Games");
    }

    #[test]
    fn deep_folders_are_added_up_but_not_kept() {
        let mut f = Fake::new();
        let mut path = String::new();
        for i in 0..10 {
            let name = format!("d{i}");
            f.folder(&path, vec![dir(&name), file("x", 1)]);
            path = if path.is_empty() { name } else { format!("{path}/{name}") };
        }
        f.folder(&path, vec![file("deep", 1000)]);
        let (tree, _) = scan_drive("D:", &mut f);
        assert_eq!(tree.nodes[0].bytes, 1010);
        // The deepest kept folder is not listed: "Look closer" can read it.
        let last = tree.nodes.iter().rposition(|n| n.is_dir).unwrap();
        assert!(!tree.nodes[last].listed);
        assert_eq!(tree.trail(last).len(), MAX_DEPTH + 1);
    }

    #[test]
    fn only_the_biggest_parts_are_kept() {
        let mut f = Fake::new();
        let items: Vec<Item> = (0..100).map(|i| file(&format!("f{i}"), i + 1)).collect();
        f.folder("", items);
        let (tree, _) = scan_drive("C:", &mut f);
        assert_eq!(tree.nodes[0].children.len(), KEEP_PER_FOLDER);
        assert_eq!(tree.nodes[0].folded, 40);
        assert_eq!(tree.nodes[0].bytes, (1..=100).sum::<u64>());
        let smallest_kept = tree.nodes[0].children.iter().map(|&c| tree.nodes[c].bytes).min().unwrap();
        assert_eq!(smallest_kept, 41);
    }

    #[test]
    fn small_folders_fold_away_and_compact_drops_them() {
        let mut f = Fake::new();
        let mut items: Vec<Item> = (0..KEEP_PER_FOLDER).map(|i| file(&format!("f{i}"), 1000)).collect();
        items.push(dir("tiny"));
        f.folder("", items);
        f.folder("tiny", vec![file("t", 1)]);
        let (tree, _) = scan_drive("C:", &mut f);
        assert!(tree.nodes.iter().all(|n| n.name != "tiny"));
        assert_eq!(tree.nodes[0].folded, 1);
        assert_eq!(tree.nodes[0].bytes, KEEP_PER_FOLDER as u64 * 1000 + 1);
    }

    #[test]
    fn a_folder_it_cant_read_counts_as_empty() {
        let mut f = Fake::new();
        f.folder("", vec![dir("Locked"), file("a", 10)]);
        let (tree, w) = scan_drive("C:", &mut f);
        assert_eq!(w.denied, 1);
        assert_eq!(tree.nodes[0].bytes, 10);
    }

    #[test]
    fn stopping_keeps_what_it_found() {
        let mut f = sample();
        f.stop_after = Some(2);
        let (tree, w) = scan_drive("C:", &mut f);
        assert!(w.partial);
        assert!(tree.nodes[0].bytes < 48_800);
    }

    #[test]
    fn empty_and_zero_size_parts() {
        let mut f = Fake::new();
        f.folder("", vec![file("empty", 0), dir("e")]);
        f.folder("e", vec![]);
        let (tree, _) = scan_drive("C:", &mut f);
        assert_eq!(tree.nodes[0].bytes, 0);
        assert!(tree.nodes[0].children.is_empty());
        assert_eq!(tree.nodes[0].folded, 2);
    }

    #[test]
    fn grafting_a_closer_look_updates_parents() {
        let mut tree = Tree::new("C:");
        let a = tree.add(0, "A", 100, true);
        tree.nodes[0].bytes = 150;
        tree.nodes[0].listed = true;
        let mut f = Fake::new();
        f.folder("A", vec![file("x", 120), dir("y")]);
        f.folder("A/y", vec![file("z", 5)]);
        let (sub, _) = scan_folder("A", &["A".to_string()], &mut f);
        assert!(graft(&mut tree, a, &sub));
        assert_eq!(tree.nodes[a].bytes, 125);
        assert!(tree.nodes[a].listed);
        assert_eq!(tree.nodes[0].bytes, 175);
        assert_eq!(tree.nodes[a].children.len(), 2);
        let names: Vec<_> = tree.nodes[a].children.iter().map(|&c| tree.nodes[c].name.clone()).collect();
        assert_eq!(names, vec!["x", "y"]);
        let x = tree.add(a, "file", 1, false);
        assert!(!graft(&mut tree, x, &sub));
        assert!(!graft(&mut tree, 9999, &sub));
    }

    #[test]
    fn paths_and_drive_letters() {
        let mut tree = Tree::new("C:");
        let a = tree.add(0, "Users", 1, true);
        let b = tree.add(a, "me", 1, true);
        assert_eq!(path(&tree, 0).unwrap(), "C:\\");
        assert_eq!(path(&tree, b).unwrap(), "C:\\Users\\me");
        assert_eq!(names_below_root(&tree, b), vec!["Users", "me"]);
        assert_eq!(path(&tree, 99), None);
        assert_eq!(drive_letter("d:"), Some("D:".into()));
        assert_eq!(drive_letter("C:\\"), Some("C:".into()));
        assert_eq!(drive_letter("C:\\Windows"), None);
        assert_eq!(drive_letter("\\\\server\\share"), None);
        assert_eq!(drive_letter("1:"), None);
        assert_eq!(drive_letter(""), None);
    }

    #[test]
    fn compact_keeps_only_reachable_nodes() {
        let mut tree = Tree::new("C:");
        let a = tree.add(0, "a", 5, true);
        tree.add(a, "b", 5, false);
        let lost = tree.add(0, "lost", 1, true);
        tree.nodes[0].children.retain(|c| *c != lost);
        let c = compact(&tree);
        assert_eq!(c.nodes.len(), 3);
        assert_eq!(c.nodes[2].parent, Some(1));
        assert_eq!(c.trail(2), vec![0, 1, 2]);
        assert!(compact(&Tree::default()).nodes.is_empty());
    }
}
