# An artifact's states: the vocabulary Alex decided on 2026-12-08 (the
# quorum file quorum-artifact-states.md, section "Decided"). Unsigned in
# prism's ruler sense. Spec: docs/spec/vocabulary.md.
#
# Pact fact lines in echo's frozen grammar (echo/src/source.rs): ASCII and
# LF only, one record per line. Lowercase identifiers are the wire keys;
# the capitalised words are labels only. The arms' keys are terni 0.9's
# serde wire: "true" / "maybe" / "false".
#
# Agreement with premises (Kalman: observability), read at a cut, for a
# question, in a frame, by a reader.
functional state_arm(1) -> 2
functional state_label(1) -> 2
functional state_means(1) -> 2
functional state_loss(1) -> 2
fact state_arm(converged, true)
fact state_label(converged, sym "Converged")
fact state_means(converged, sym "every premise it read agrees")
fact state_arm(stale, maybe)
fact state_label(stale, sym "Stale")
fact state_means(stale, sym "a premise it read moved since <cut>")
fact state_loss(stale, sym "the moved premise")
fact state_arm(signed, maybe)
fact state_label(signed, sym "Signed")
fact state_means(signed, sym "a signed exception, with who and \"because\"")
fact state_loss(signed, sym "the signer's ruler: who, and \"because\"")
fact state_arm(gap, maybe)
fact state_label(gap, sym "Gap")
fact state_means(gap, sym "no premises linked: we can't say; never green")
fact state_loss(gap, sym "unobservable")
fact state_arm(tension, maybe)
fact state_label(tension, sym "Tension")
fact state_means(tension, sym "two linked readings disagree for one question")
fact state_loss(tension, sym "the two readings that disagree, for the one question")
fact state_arm(unreadable, false)
fact state_label(unreadable, sym "Unreadable")
fact state_means(unreadable, sym "refused / nonsense / couldn't compute")
#
# Reach (Kalman: controllability / reachability), decided by what the
# receiver holds: reach(key, label, meaning).
functional reach(1) -> 2
functional reach(1) -> 3
fact reach(ours, sym "Ours", sym "nobody outside holds anything")
fact reach(shared, sym "Shared", sym "they hold a name we can still repoint (ref, URL, the running service)")
fact reach(theirs, sym "Theirs", sym "they hold the bytes; a correction is only an offer (Mirror. Offer. Wait.)")
#
# terni's three arms: arm(wire key, label).
functional arm(1) -> 2
fact arm(true, sym "True")
fact arm(maybe, sym "Maybe")
fact arm(false, sym "False")
#
# affected = Stale x Theirs (and Stale x Shared for what was seen
# meanwhile): computed, never stored.
