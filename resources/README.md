# Resources
This folder contains various audio files used for testing or within examples.

Some songs are used under creative commons licenses ([Ben Sharp/Cloudkicker](https://cloudkicker.bandcamp.com/)):
* `Cloudkicker - 2011 07.[mp3,dca1]` – [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/)
* `Cloudkicker - Making Will Mad.[opus,webm]` – [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)
* `Cloudkicker - Making Will Mad (cues first).webm` – the first 40 s of the above at a lower bitrate, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)

`hls` is `loop.wav`, repeated for 40 seconds, as an HLS playlist with fragmented MP4 segments. Made with:

```sh
ffmpeg -stream_loop -1 -i loop.wav -t 40 -ac 1 -ar 44100 -c:a aac -b:a 24k -f hls -hls_time 10 -hls_playlist_type vod \
  -hls_segment_type fmp4 -hls_fmp4_init_filename init.mp4 -hls_segment_filename "seg%d.m4s" list.m3u8
```

All sound files are made by contributors.
