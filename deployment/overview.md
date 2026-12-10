Formats [TOML](https://toml.io) files.

## Install and setup

In your project's directory with a dprint.json file, run:

```shellsession
dprint add toml
```

This will update your config file to have an entry for the plugin. Then optionally specify a `"toml"` property to add configuration:

```jsonc
{
  "toml": {
    // toml config goes here
  },
  "plugins": [
    "npm:@dprint/toml@x.x.x"
  ]
}
```
