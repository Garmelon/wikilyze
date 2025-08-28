use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::data::adjacency_list::AdjacencyList;
use crate::data::info::{LinkInfo, PageInfo};
use crate::data::store;
use crate::util;

#[derive(Deserialize)]
struct FilterFile {
    title: String,
    language: String,
}

fn filter_pages(
    data: &AdjacencyList<PageInfo, LinkInfo>,
    keep: HashSet<String>,
) -> AdjacencyList<PageInfo, LinkInfo> {
    // Map from old to new indices. Only contains entries for pages to keep.
    let mut index_map = HashMap::new();
    for (page_idx, page) in data.pages() {
        if keep.contains(&util::normalize_link(&page.data.title)) {
            index_map.insert(page_idx, index_map.len() as u32);
        }
    }

    // Create new adjacency list in a single pass
    let mut result = AdjacencyList::default();
    for (page_idx, page) in data.pages() {
        let Some(new_idx) = index_map.get(&page_idx) else {
            continue;
        };

        let actual_new_idx = result.push_page(page.data.clone());
        assert!(*new_idx == actual_new_idx);

        for (_, link) in data.links(page_idx) {
            if let Some(to) = index_map.get(&link.to) {
                result.push_link(*to, link.data);
            }
        }
    }

    result
}

pub fn reexport(
    from: &Path,
    to: &Path,
    in_parens: Option<bool>,
    in_structure: Option<bool>,
    filter: Option<PathBuf>,
) -> io::Result<()> {
    eprintln!(">> Import");
    let mut from = BufReader::new(File::open(from)?);
    let mut data = store::read_adjacency_list(&mut from)?;

    eprintln!(">> Consistency check");
    data.check_consistency();

    if in_parens.is_some() || in_structure.is_some() || filter.is_some() {
        eprintln!(">> Filtering");

        let mut data2 = AdjacencyList::default();
        for (page_idx, page) in data.pages() {
            data2.push_page(page.data.clone());
            for (_, link) in data.links(page_idx) {
                if in_parens.is_some_and(|v| v != link.data.in_parens()) {
                    continue;
                }

                if in_structure.is_some_and(|v| v != link.data.in_structure()) {
                    continue;
                }

                data2.push_link(link.to, link.data);
            }
        }

        data = data2;

        if let Some(filter) = filter {
            let filter = fs::read_to_string(filter)?;
            let filter = serde_json::from_str::<Vec<FilterFile>>(&filter).unwrap();
            let keep = filter
                .into_iter()
                .filter(|f| f.language == "en")
                .map(|f| f.title)
                .map(|t| util::normalize_link(&t))
                .collect::<HashSet<_>>();
            data = filter_pages(&data, keep);
        }
    }

    eprintln!(">> Export");
    let mut to = BufWriter::new(File::create(to)?);
    store::write_adjacency_list(&data, &mut to)?;

    Ok(())
}
