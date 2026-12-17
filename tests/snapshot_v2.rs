use skylyn::core::{
    Fact,
    snapshot::{IdentityLedger, Incomplete, scan},
};

#[test]
fn complete_census_can_cross_128_and_include_empty_pages() {
    let result = scan::<32>(16, |cursor, page| {
        if cursor == 0 {
            return Ok((0, 1));
        }
        let n = usize::try_from((130 - cursor).clamp(0, 32)).unwrap();
        for (offset, slot) in page[..n].iter_mut().enumerate() {
            *slot = cursor + offset as i64;
        }
        Ok((n, if n == 32 { cursor + 32 } else { 0 }))
    });
    assert_eq!(result.pages, 6);
    assert_eq!(result.complete().unwrap(), (1..130).collect::<Vec<_>>());
}

#[test]
fn budget_exhaustion_and_page_ceiling_leave_only_positive_evidence() {
    let result = scan::<2>(4, |cursor, page| {
        if cursor != 0 {
            return Err(Incomplete::Budget);
        }
        page[0] = 3;
        Ok((1, 4))
    });
    assert_eq!(result.handles, [3]);
    assert_eq!(result.complete(), Err(Incomplete::Budget));
    assert_eq!(
        scan::<2>(1, |_, _| Ok((0, 1))).complete(),
        Err(Incomplete::PageLimit)
    );
}

#[test]
fn repeated_cursor_or_handle_invalidates_even_the_prefix() {
    for repeat_cursor in [false, true] {
        let result = scan::<2>(4, |cursor, page| {
            page[0] = if cursor == 0 || !repeat_cursor { 3 } else { 4 };
            Ok((1, if repeat_cursor || cursor == 0 { 4 } else { 5 }))
        });
        assert!(result.handles.is_empty());
        assert_eq!(result.complete(), Err(Incomplete::InvalidPage));
    }
}

#[test]
fn reused_or_transformed_handle_gets_a_new_actor_lifetime() {
    let mut ledger = IdentityLedger::default();
    assert_eq!(
        ledger
            .observe(1, 10, 10, [(8, 77)])
            .unwrap()
            .host_generation,
        Fact::Unknown
    );
    let first = ledger.own(8).unwrap().id;
    assert_eq!(
        ledger.observe(1, 20, 21, []).unwrap_err(),
        Incomplete::ClockChanged
    );
    assert_eq!(ledger.own(8).unwrap().id, first);
    ledger.observe(1, 20, 20, [(8, 77)]).unwrap();
    assert_eq!(ledger.own(8).unwrap().id, first);
    ledger.observe(1, 30, 30, []).unwrap();
    assert!(ledger.own(8).is_none());
    ledger.observe(1, 40, 40, [(8, 77)]).unwrap();
    let returned = ledger.own(8).unwrap().id;
    assert_ne!(returned, first);
    ledger.observe(1, 50, 50, [(8, 91)]).unwrap();
    assert_ne!(ledger.own(8).unwrap().id, returned);
    assert_eq!(
        ledger.observe(1, 50, 50, [(8, 77)]).unwrap_err(),
        Incomplete::ClockChanged
    );
    assert_eq!(ledger.own(8).unwrap().ty, 91);
}
