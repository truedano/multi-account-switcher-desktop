use crate::models::Account;
use std::collections::HashMap;

pub fn normalize(accounts: &[Account]) -> Vec<Account> {
    accounts
        .iter()
        .cloned()
        .enumerate()
        .map(|(index, mut acc)| {
            acc.sort_order = index;
            acc
        })
        .collect()
}

pub fn move_up(accounts: &[Account], account_id: &str) -> Vec<Account> {
    let mut sorted = accounts.to_vec();
    sorted.sort_by_key(|a| a.sort_order);
    if let Some(index) = sorted.iter().position(|a| a.id == account_id) {
        if index > 0 {
            sorted.swap(index, index - 1);
        }
    }
    normalize(&sorted)
}

pub fn move_down(accounts: &[Account], account_id: &str) -> Vec<Account> {
    let mut sorted = accounts.to_vec();
    sorted.sort_by_key(|a| a.sort_order);
    if let Some(index) = sorted.iter().position(|a| a.id == account_id) {
        if index + 1 < sorted.len() {
            sorted.swap(index, index + 1);
        }
    }
    normalize(&sorted)
}

pub fn reorder(accounts: &[Account], ordered_ids: &[String]) -> Vec<Account> {
    let by_id: HashMap<&str, &Account> = accounts.iter().map(|a| (a.id.as_str(), a)).collect();
    let mut result = Vec::with_capacity(accounts.len());
    for id in ordered_ids {
        if let Some(acc) = by_id.get(id.as_str()) {
            result.push((*acc).clone());
        }
    }
    for acc in accounts {
        if !ordered_ids.iter().any(|id| id == &acc.id) {
            result.push(acc.clone());
        }
    }
    normalize(&result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc(id: &str, sort_order: usize) -> Account {
        Account {
            id: id.to_string(),
            display_name: id.to_string(),
            start_url: None,
            last_url: None,
            sort_order,
            group: None,
            note: None,
            desktop_ua: false,
        }
    }

    #[test]
    fn reorder_follows_given_ids_and_appends_remaining() {
        let items = vec![acc("a", 0), acc("b", 1), acc("c", 2)];
        let result = reorder(&items, &["c".to_string(), "a".to_string()]);
        let ids: Vec<&str> = result.iter().map(|a| a.id.as_str()).collect();
        let orders: Vec<usize> = result.iter().map(|a| a.sort_order).collect();
        assert_eq!(ids, vec!["c", "a", "b"]);
        assert_eq!(orders, vec![0, 1, 2]);
    }

    #[test]
    fn move_up_and_move_down_swap_adjacent_and_clamp_edges() {
        let items = vec![acc("a", 0), acc("b", 1), acc("c", 2)];
        let up_a = move_up(&items, "a");
        assert_eq!(up_a.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), vec!["a", "b", "c"]);

        let up_b = move_up(&items, "b");
        assert_eq!(up_b.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), vec!["b", "a", "c"]);

        let down_b = move_down(&items, "b");
        assert_eq!(down_b.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), vec!["a", "c", "b"]);

        let down_c = move_down(&items, "c");
        assert_eq!(down_c.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), vec!["a", "b", "c"]);
    }
}
