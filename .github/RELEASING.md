# Publishing `tiled`

Merge the version bump into `main` and wait for CI to pass. Tag the release
commit with an annotated `v<version>` tag matching `Cargo.toml`, then push that
tag to `mapeditor/rs-tiled` with an explicit refspec. For example, after
setting `tag` to the tag name:

```sh
git push origin "refs/tags/$tag:refs/tags/$tag"
```

Pushing the new tag runs `publish.yml`. It publishes to crates.io using a
short-lived token from GitHub Actions. Check the workflow run and the version
on crates.io before announcing the release. No Cargo API secret is needed.

## One-time setup

1. In the repository settings, create the `crates-io` environment. Under
   deployment branches and tags, select only tags matching `v*`. Restrict who
   can create, update or delete release tags with a GitHub tag ruleset.
2. In the [`tiled` crate settings](https://crates.io/crates/tiled/settings),
   add a GitHub trusted publisher: owner `mapeditor`, repository `rs-tiled`,
   workflow filename `publish.yml`, environment `crates-io`.
