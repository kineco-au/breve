# `breve serve`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Open a Breve file in the browser, to edit its markup beside its drawing.

Serves one page on 127.0.0.1 (or --address), prints its URL on standard output, and opens it in the browser. The page shows the markup and the score drawn as SVG. The drawing follows the markup as it is typed, and its errors are listed as they appear; the file is written only by Save, and not while the markup has errors. Export PDF saves the markup as it stands as a PDF, through the browser's save dialog where it has one. Ctrl-C stops the server.

Drawing runs `breve-render` from the PATH, as `breve render` does. Without it, the markup can still be edited and saved.

Only requests to the printed address are answered, and saves from other sites are refused.

**Usage:** `breve serve [OPTIONS] <FILE>`

Exits 0 when stopped, and 2 when FILE cannot be read or the port cannot be used.

###### **Arguments:**

* `<FILE>` — The Breve file to edit

###### **Options:**

* `--address <ADDRESS>` — The address to listen on. Another than 127.0.0.1 can expose the file to the network: it is for a container, whose port is published to the host's 127.0.0.1

  Default value: `127.0.0.1`
* `--port <PORT>` — The port to listen on; 0 picks a free one

  Default value: `0`
* `--no-open` — Print the URL without opening the browser
