%% checks.nif-smoke (docs/spec/nif.md §8): the built NIF, inside the BEAM.
%%
%% smoke:main(Vectors), Vectors = docs/spec/echo-vectors, with the library
%% built under `pain-probe`:
%%   (a) a receipt Match (m01) and a Mismatch (x07), their terms checked;
%%       an `Open` token comes back settled; a certificate replays (v01);
%%   (b) a store that panics inside echo's path answers one `{pain, ...}`
%%       term, as a value; the process that called is alive after it, and
%%       its next call settles.
%% Any mismatch is a badmatch: the check exits non-zero.
-module(smoke).
-export([main/1]).

main(Vectors) ->
    Receipts = filename:join(Vectors, "receipt"),
    {R1, C1, S1} = vector(Receipts, "m01-one-file"),
    {true, match} = M = prism_nif:check_receipt(R1, C1, S1),
    say("m01-one-file", M),

    {R2, C2, S2} = vector(Receipts, "x07-bad-record-hash"),
    Rec = <<"record      833ece6f3d6bafd0e375c42e8e4c2778d3407660fcc8155ee56241b871a0bf1">>,
    Expected = <<Rec/binary, "6">>,
    Found = <<Rec/binary, "0">>,
    {true, {mismatch, {line, 8}, Expected, Found}} = X = prism_nif:check_receipt(R2, C2, S2),
    say("x07-bad-record-hash", X),

    Open = make_ref(),
    {settled, Open, {true, match}} = O = prism_nif:check_receipt(R1, C1, S1, Open),
    say("m01-one-file, opened", O),

    V01 = filename:join([Vectors, "mirror", "fixtures", "pos-v01"]),
    {ok, Cert} = file:read_file(filename:join(V01, "certificate")),
    {ok, Record} = file:read_file(filename:join(V01, "record")),
    {ok, Source} = file:read_file(filename:join(V01, "source.pact")),
    {'maybe', {unknown, unreplayed, budget}} = V = prism_nif:replay_certificate(Cert, Record, Source),
    say("pos-v01 certificate", V),

    %% (b) pain, in a process of its own, watched from here.
    Self = self(),
    Worker = spawn(fun() ->
        P = prism_nif:check_receipt(R1, C1, <<"pain-probe">>),
        Self ! {pain_answer, self(), P},
        receive again -> Self ! {again, self(), prism_nif:check_receipt(R1, C1, S1)} end,
        receive stop -> ok end
    end),
    Ref = monitor(process, Worker),
    Pain = receive {pain_answer, Worker, P} -> P after 60000 -> exit(no_pain_answer) end,
    {pain, Call, {{File, Line, Column}, Heard}} = Pain,
    32 = byte_size(Call),
    true = is_binary(File) andalso is_integer(Line) andalso is_integer(Column),
    3 = length(Heard),
    true = lists:all(fun(H) -> byte_size(H) =:= 32 end, Heard),
    true = is_process_alive(Worker),
    say("pain-probe", Pain),
    Worker ! again,
    {true, match} = Again = receive {again, Worker, A} -> A after 60000 -> exit(no_second_answer) end,
    true = is_process_alive(Worker),
    say("after pain, same process", Again),
    Worker ! stop,
    receive {'DOWN', Ref, process, Worker, normal} -> ok after 60000 -> exit(no_down) end,
    io:format("nif-smoke: pass~n"),
    ok.

say(What, Term) ->
    io:format("~s: ~p~n", [What, Term]).

%% A receipt vector: the receipt, the call (its file without `repo`), and
%% the fixture store's path.
vector(Receipts, Name) ->
    Dir = filename:join(Receipts, Name),
    {ok, Receipt} = file:read_file(filename:join(Dir, "receipt")),
    {ok, CallFile} = file:read_file(filename:join(Dir, "call")),
    Lines = binary:split(CallFile, <<"\n">>, [global, trim]),
    [<<"repo", Repo0/binary>> | Rest] = Lines,
    Repo = string:trim(Repo0),
    Call = iolist_to_binary([[L, $\n] || L <- Rest]),
    Store = filename:join([Receipts, "fixtures", <<Repo/binary, ".git">>]),
    {Receipt, Call, iolist_to_binary(Store)}.
