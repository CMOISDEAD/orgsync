use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy)]
pub struct TreeItem<'a> {
    pub id: &'a str,
    pub parent_id: Option<&'a str>,
    pub position: &'a str,
}

pub fn tree_order(items: &[TreeItem]) -> Vec<usize> {
    let known: HashSet<&str> = items.iter().map(|item| item.id).collect();
    let mut children: HashMap<Option<&str>, Vec<usize>> = HashMap::new();
    for (index, item) in items.iter().enumerate() {
        let parent = item.parent_id.filter(|parent| known.contains(parent));
        children.entry(parent).or_default().push(index);
    }
    for siblings in children.values_mut() {
        siblings.sort_by(|&a, &b| {
            (items[b].position, items[b].id).cmp(&(items[a].position, items[a].id))
        });
    }
    let mut ordered = Vec::with_capacity(items.len());
    let mut stack = children.remove(&None).unwrap_or_default();
    while let Some(index) = stack.pop() {
        if let Some(kids) = children.remove(&Some(items[index].id)) {
            stack.extend(kids);
        }
        ordered.push(index);
    }
    ordered
}
