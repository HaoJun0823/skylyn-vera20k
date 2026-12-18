//! Read-only native checks, enabled explicitly for host contract runs.
use super::*;

thread_local! { static FIRST_CURSOR: std::cell::Cell<i64> = const {std::cell::Cell::new(0)}; }

pub(super) fn sample(seat: House, now: u64) {
    if now == 5 {
        let cursor = FIRST_CURSOR.get();
        if cursor > 0 {
            let mut query = Find::objects()
                .owned_by(seat)
                .where_prop(Prop::OnMap, Op::Eq, 1);
            let reuse = query.page(&mut [NO_HANDLE; 4], cursor);
            log(&format!(
                "phase2 U02 reused_prior_tick_cursor={cursor} response={reuse:?}"
            ));
        }
    }
    if now != 0 {
        return;
    }
    let mut query = Find::objects()
        .owned_by(seat)
        .where_prop(Prop::OnMap, Op::Eq, 1);
    let mut page = [NO_HANDLE; 4];
    let first = query.page(&mut page, 0);
    let first_ids = page;
    if let Ok((_, cursor)) = first {
        FIRST_CURSOR.set(cursor);
    }
    let second = first
        .as_ref()
        .ok()
        .filter(|(_, cursor)| *cursor > 0)
        .map(|(_, cursor)| query.page(&mut page, *cursor));
    log(&format!(
        "phase2 U02 tick={now} own_page_a={first:?} first_ids={first_ids:?} own_page_b={second:?} second_ids={page:?} generation=unavailable"
    ));
    let shooter = first_ids
        .into_iter()
        .find(|&id| id != NO_HANDLE && client::get(Techno(id), Prop::Owner) == Ok(seat.0));
    if let Some(shooter) = shooter {
        // M20: a direct sim get has no viewpoint. Query one OWN cell
        // with the correct seat, never use a hidden dynamic map value.
        if let Ok(raw) = client::get(Techno(shooter), Prop::Cell) {
            if raw != NO_HANDLE {
                let point = vera20k_sdk::Cell(raw);
                let direct = client::get(point, Prop::Revealed);
                let mut visible = Find::cells().within(point, 1, 1).seen_by(seat)
                    .where_prop(Prop::Revealed, Op::Eq, 1);
                let mut page = [NO_HANDLE; 1];
                let shown = visible.page(&mut page, 0);
                log(&format!("m20 viewpoint own_cell direct={direct:?} explicit={shown:?} same={}", page[0] == raw));
            }
        }
        let mut house_view =
            Find::objects()
                .owned_by(seat)
                .seen_by(seat)
                .where_prop(Prop::Engage, Op::Eq, 1);
        let mut object_view = Find::objects()
            .owned_by(seat)
            .seen_by(House(shooter))
            .where_prop(Prop::Engage, Op::Eq, 1);
        let reply = |q: &mut Find| q.page(&mut [NO_HANDLE; 1], 0);
        log(&format!(
            "phase2 U03 own-only shooter={shooter} house={:?} object={:?}",
            reply(&mut house_view),
            reply(&mut object_view)
        ));
    }
}
