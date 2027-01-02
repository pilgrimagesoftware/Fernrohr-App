//! A kind's choice in every open list of the kind (D1), the sort and search
//! over hidden columns (D6), and a header drag (D5).

use super::{A, B, LISTS, choice, choose, listing, recorded, start, without};
use crate::config::workspace::SortState;
use crate::util::shell::SortDefaults;
use gpui_kit::TestAppContext;

/// Spec: a choice made for a kind shows at once in its lists in other
/// contexts, and hides nothing of another kind's.
#[gpui_kit::test]
async fn a_choice_reaches_every_open_list_of_its_kind(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let mut first = listing(cx, list, A);
        let mut second = listing(cx, list, B);
        let before = first.columns(list, A);
        assert_eq!(second.columns(list, B), before, "{list:?}");

        choose(cx, list, choice(&[], &[list.column]));

        let after = without(&before, list.column);
        assert_ne!(after, before, "{list:?} had the column");
        assert_eq!(first.columns(list, A), after, "{list:?}");
        assert_eq!(second.columns(list, B), after, "{list:?}");
    }
}

/// A list opened later starts with the choice, in its order.
#[gpui_kit::test]
async fn a_new_list_opens_with_its_kinds_columns(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        choose(cx, list, choice(&[list.column, list.default_sort.0], &[]));
        let columns = listing(cx, list, A).columns(list, A);
        let place = |column: &str| columns.iter().position(|id| id == column);
        assert!(
            place(list.column) < place(list.default_sort.0),
            "{list:?}: {columns:?}"
        );
    }
}

/// Spec: a header drag changes the kind's order, in its other lists too.
#[gpui_kit::test]
async fn a_header_drag_reorders_every_list_of_the_kind(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        // Another cluster's column, which the drag must not lose.
        choose(cx, list, choice(&["elsewhere"], &[list.column]));
        let mut first = listing(cx, list, A);
        let mut second = listing(cx, list, B);
        let mut expected = first.columns(list, A);
        let moved = expected.remove(0);
        expected.insert(1, moved);

        first.drag(list, A, 0, 1);

        assert_eq!(first.columns(list, A), expected, "{list:?}");
        assert_eq!(second.columns(list, B), expected, "{list:?}");
        let recorded = recorded(cx, list).expect("the drag is recorded");
        assert!(
            recorded.order.iter().any(|id| id == "elsewhere"),
            "{list:?}"
        );
        assert_eq!(recorded.hidden, [list.column], "{list:?}");
    }
}

/// Spec: hiding the sorted column sorts by the default, and leaves the
/// remembered sort for when it shows again. The keyboard's sort steps pass
/// over hidden columns.
#[gpui_kit::test]
async fn hiding_the_sorted_column_falls_back_to_the_default_sort(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let mut shell = listing(cx, list, A);
        let default = list.default_sort;
        let default = Some((default.0.to_string(), default.1));
        assert_eq!(shell.drawn(list, A).sort, default, "{list:?}");
        shell.press("shift-.");
        let (sorted, _) = shell.drawn(list, A).sort.expect("always sorted");
        assert_ne!(sorted, list.default_sort.0, "{list:?}");
        let remembered = Some(SortState {
            column: sorted.clone(),
            ascending: true,
        });
        assert_eq!(cx.update(|cx| SortDefaults::get(cx, list.key)), remembered);

        choose(cx, list, choice(&[], &[&sorted]));

        assert_eq!(shell.drawn(list, A).sort, default, "{list:?}");
        assert_eq!(
            cx.update(|cx| SortDefaults::get(cx, list.key)),
            remembered,
            "{list:?}"
        );
        for _ in 0..shell.columns(list, A).len() {
            shell.press("shift-.");
            let (now, _) = shell.drawn(list, A).sort.expect("always sorted");
            assert_ne!(now, sorted, "{list:?} sorted by a hidden column");
        }
    }
}

/// Spec: the search matches what the list shows.
#[gpui_kit::test]
async fn the_search_ignores_hidden_columns(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let mut shell = listing(cx, list, A);
        shell.press("/");
        shell.vcx.simulate_input(list.only_there);
        assert_eq!(shell.drawn(list, A).rows, 1, "{list:?} finds it shown");

        choose(cx, list, choice(&[], &[list.column]));
        assert_eq!(shell.drawn(list, A).rows, 0, "{list:?} finds it hidden");

        choose(cx, list, choice(&[], &[]));
        assert_eq!(shell.drawn(list, A).rows, 1, "{list:?} finds it again");
    }
}
