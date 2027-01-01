use async_trait::async_trait;
use bytes::Bytes;
use futures::StreamExt;
use reqwest::{header::HeaderMap, Client, Response, Url};
use stream_lib::Event;
use symphonia::core::io::MediaSource;
use tokio_util::io::StreamReader;

use crate::input::{
    AsyncAdapterStream,
    AsyncReadOnlySource,
    AudioStream,
    AudioStreamError,
    Compose,
    Input,
};

/// Lazy HLS stream
///
/// # Note:
///
/// `Compose::create` for this struct panics if called outside of a
/// tokio executor since it uses background tasks.
#[derive(Debug)]
pub struct HlsRequest {
    /// HTTP client
    client: Client,
    /// URL of hls playlist
    request: String,
    /// Headers of the request
    headers: HeaderMap,
}

impl HlsRequest {
    #[must_use]
    /// Create a lazy HLS request.
    pub fn new(client: Client, request: String) -> Self {
        Self::new_with_headers(client, request, HeaderMap::default())
    }

    #[must_use]
    /// Create a lazy HTTP request.
    pub fn new_with_headers(client: Client, request: String, headers: HeaderMap) -> Self {
        HlsRequest {
            client,
            request,
            headers,
        }
    }

    fn create_stream(&mut self) -> Result<AsyncReadOnlySource, AudioStreamError> {
        let request = self
            .client
            .get(&self.request)
            .headers(self.headers.clone())
            .build()
            .map_err(|why| AudioStreamError::Fail(why.into()))?;

        let init = init_section(
            self.client.clone(),
            self.request.clone(),
            self.headers.clone(),
        );
        let hls = stream_lib::download_hls(self.client.clone(), request, None);

        let segments = hls.map(|ev| match ev {
            Event::Bytes { bytes } => Ok(bytes),
            Event::End => Ok(Bytes::new()),
            Event::Error { error } => Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                error,
            )),
        });
        let stream = Box::new(StreamReader::new(
            futures::stream::once(Box::pin(init)).chain(segments),
        ));

        Ok(AsyncReadOnlySource { stream })
    }
}

/// Fetch the initialisation section that the playlist at `playlist` names.
/// Fragmented MP4 segments cannot be read without it, and `stream_lib` fetches
/// only the segments. Empty if the playlist names none, as with MPEG-TS.
async fn init_section(
    client: Client,
    playlist: String,
    headers: HeaderMap,
) -> std::io::Result<Bytes> {
    let fetch = |url: Url| client.get(url).headers(headers.clone()).send();
    let url = Url::parse(&playlist).map_err(std::io::Error::other)?;

    let response = fetch(url)
        .await
        .and_then(Response::error_for_status)
        .map_err(std::io::Error::other)?;
    // A relative link starts from where a redirect led.
    let base = response.url().clone();
    let text = response.text().await.map_err(std::io::Error::other)?;

    let Some(init) = init_uri(&text) else {
        return Ok(Bytes::new());
    };
    let response = fetch(base.join(init).map_err(std::io::Error::other)?)
        .await
        .and_then(Response::error_for_status)
        .map_err(std::io::Error::other)?;
    response.bytes().await.map_err(std::io::Error::other)
}

/// The link of a playlist's first `EXT-X-MAP` tag.
fn init_uri(playlist: &str) -> Option<&str> {
    playlist
        .lines()
        .find_map(|line| line.trim().strip_prefix("#EXT-X-MAP:"))?
        .split_once("URI=\"")?
        .1
        .split_once('"')
        .map(|(uri, _)| uri)
}

#[async_trait]
impl Compose for HlsRequest {
    fn create(&mut self) -> Result<AudioStream<Box<dyn MediaSource>>, AudioStreamError> {
        self.create_stream().map(|input| {
            let stream = AsyncAdapterStream::new(Box::new(input), 64 * 1024);

            AudioStream {
                input: Box::new(stream) as Box<dyn MediaSource>,
            }
        })
    }

    async fn create_async(
        &mut self,
    ) -> Result<AudioStream<Box<dyn MediaSource>>, AudioStreamError> {
        self.create()
    }

    fn should_create_async(&self) -> bool {
        true
    }
}

impl From<HlsRequest> for Input {
    fn from(val: HlsRequest) -> Self {
        Input::Lazy(Box::new(val))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{constants::test_data::*, input::input_tests::*};
    use std::path::Path;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    /// Serves `resources/hls`, whose segments cannot be read without the
    /// initialisation section the playlist names, and gives the playlist's URL.
    async fn serve_hls() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut request = vec![0; 4096];
                    let n = socket.read(&mut request).await.unwrap();
                    let request = String::from_utf8_lossy(&request[..n]);
                    let path = request.split(' ').nth(1).unwrap();
                    let name = Path::new(path).file_name().unwrap();
                    let body = std::fs::read(Path::new(HLS_DIR_TARGET).join(name)).unwrap();
                    let head = format!(
                        "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                        body.len()
                    );
                    drop(socket.write_all(head.as_bytes()).await);
                    drop(socket.write_all(&body).await);
                });
            }
        });
        format!("http://{address}/hls/list.m3u8")
    }

    #[test]
    fn init_uri_is_found() {
        let named =
            "#EXTM3U\n#EXT-X-MAP:BYTERANGE=\"9@0\",URI=\"a/i.mp4?k=1,2\"\r\n#EXTINF:1,\ns\n";
        assert_eq!(init_uri(named), Some("a/i.mp4?k=1,2"));
        assert_eq!(init_uri("#EXTM3U\n#EXTINF:1,\ns.ts\n"), None);
    }

    #[tokio::test]
    #[ntest::timeout(10_000)]
    async fn fmp4_hls_track_plays() {
        let url = serve_hls().await;
        track_plays_mixed(|| HlsRequest::new(Client::new(), url)).await;
    }

    #[tokio::test]
    #[ntest::timeout(10_000)]
    async fn fmp4_hls_forward_seek_correct() {
        let url = serve_hls().await;
        forward_seek_correct(|| HlsRequest::new(Client::new(), url)).await;
    }

    #[tokio::test]
    #[ntest::timeout(10_000)]
    async fn fmp4_hls_backward_seek_correct() {
        let url = serve_hls().await;
        backward_seek_correct(|| HlsRequest::new(Client::new(), url)).await;
    }
}
