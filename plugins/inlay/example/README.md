# inlay-example

Six pages for `parallax-inlay`: every control, a 1,000-row list with a frame read-out, glass chrome over a feed, cut
shapes under a sliding card, a change the app refuses, and a pane of glass to drag over a video, a map and a web
page. `cargo parallax run -- --page views`, in this directory, opens on one
(`controls`, `rows`, `glass`, `shapes`, `refused`, `views`); the web takes `?page=views`, Android the `page` intent
extra. A plain `cargo run` copies no assets, so the video stays black.
