pub fn one() -> u32 {
    1
}
// coverage: skip(unreachable: an arm the types exclude)
pub fn two() -> u32 { 2 }
// coverage: skip-start(environment: only a LAPACK fault reaches it)
pub fn three() -> u32 {
    3
}
// coverage: skip-end
// coverage: skip(feature: only fate-metal reaches it)
pub fn four() -> u32 { 4 }
