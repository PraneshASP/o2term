# o2term

Terminal TUI for monitoring markets on `o2.app`.

![o2term demo](assets/demo.png)

## Install
Requires Rust (stable).

```bash
cargo install o2term
```

## Run

```bash
o2term
```

## Keybinds

- `j` / `k` (or arrows): select market
- `r`: refresh
- `q`: quit

## Notes

- Refresh cadence is controlled by `REFRESH_EVERY` in `src/config.rs` (default `900ms`).
- Order book/trades show per-row USD notional when there’s enough width.

## License

This project is licensed under the MIT license ([LICENSE] or <http://opensource.org/licenses/MIT>)

[LICENSE]: ./LICENSE
