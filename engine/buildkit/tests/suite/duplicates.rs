//! Data with ids named twice.

use crate::common::*;
use buildkit::*;

#[test]
fn data_with_a_doubled_id_is_refused() {
    let mut s = build(&g1());
    s.add_opening(&kit(), 0, ((0, 0), (6, 0)), 1, "door").unwrap();
    let mut data = s.to_data();
    let mut o = data.openings[0].clone();
    o.a = (4, 0);
    o.b = (5, 0);
    data.openings.push(o);
    assert_eq!(Shell::from_data(&kit(), &data).unwrap_err(), vec![RejectCode::DataDuplicateId]);
}
