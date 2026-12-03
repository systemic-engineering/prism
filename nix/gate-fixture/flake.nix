{
  # nix/gate-test.sh's fixture for nix/gate.sh: four checks, one of each
  # outcome the gate must name. No inputs, so it evaluates and builds without
  # fetching anything; the builders are /bin/sh and its builtins only.
  #   pass        builds
  #   fail        its builder exits 1
  #   after-fail  depends on fail, so it is never built
  #   throws      does not evaluate
  #   independent builds, slowly, beside fail; it is new on every run (the
  #               test writes ./nonce into its copy of this flake), so it
  #               is only built when the gate keeps going past a failure
  outputs =
    { self }:
    let
      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      mk =
        system: name: script:
        derivation {
          inherit name system;
          builder = "/bin/sh";
          args = [
            "-c"
            script
          ];
        };
      checks =
        system:
        let
          fail = mk system "gate-fixture-fail" "echo 'gate-fixture: this check fails on purpose' >&2; exit 1";
        in
        {
          pass = mk system "gate-fixture-pass" "echo ok > $out";
          inherit fail;
          after-fail = mk system "gate-fixture-after-fail" "echo ${fail} > $out";
          throws = throw "gate-fixture: this check does not evaluate";
          independent = mk system "gate-fixture-independent" ''
            # nonce: ${if builtins.pathExists ./nonce then builtins.readFile ./nonce else "none"}
            i=0; while [ $i -lt 300000 ]; do i=$((i+1)); done
            echo ok > $out
          '';
        };
    in
    {
      checks = builtins.listToAttrs (
        map (system: {
          name = system;
          value = checks system;
        }) systems
      );
    };
}
