%% prism_nif: the module the NIF library binds to (rustler::init!("prism_nif")).
%% docs/spec/nif.md. The library is loaded from $PRISM_NIF_DIR/prism_nif
%% (the BEAM appends the platform's extension, .so).
-module(prism_nif).
-export([replay_certificate/3, replay_certificate/4,
         check_receipt/3, check_receipt/4]).
-nifs([replay_certificate/3, replay_certificate/4,
       check_receipt/3, check_receipt/4]).
-on_load(init/0).

init() ->
    Dir = os:getenv("PRISM_NIF_DIR", "."),
    erlang:load_nif(filename:join(Dir, "prism_nif"), 0).

replay_certificate(_Certificate, _Record, _Source) ->
    erlang:nif_error(not_loaded).
replay_certificate(_Certificate, _Record, _Source, _Open) ->
    erlang:nif_error(not_loaded).
check_receipt(_Receipt, _Call, _Store) ->
    erlang:nif_error(not_loaded).
check_receipt(_Receipt, _Call, _Store, _Open) ->
    erlang:nif_error(not_loaded).
