use crate::{
    client::DocClient,
    ipc::{DocRequest, DocResponse, DocumentPath},
};
use alloc::vec::Vec;
use anyhow::{bail, ensure, Context, Result};

pub fn open(client: &mut impl DocClient, path: DocumentPath) -> Result<(u64, u32)> {
    let handle = match client.request(DocRequest::Open { path })? {
        DocResponse::Opened { handle } if handle != 0 => handle,
        DocResponse::Err(error) => bail!("{error}"),
        _ => bail!("unexpected Open response"),
    };
    let count = (|| -> Result<u32> {
        match client.request(DocRequest::PageCount { handle })? {
            DocResponse::PageCount { count } => {
                ensure!(
                    count > 0 && count <= 100_000,
                    "invalid or excessive page count"
                );
                Ok(count)
            }
            DocResponse::Err(error) => bail!("{error}"),
            _ => bail!("unexpected PageCount response"),
        }
    })();
    let total_pages = match count {
        Ok(count) => count,
        Err(error) => {
            let _ = client.request(DocRequest::Close { handle });
            return Err(error);
        }
    };
    Ok((handle, total_pages))
}

pub fn dimensions(client: &mut impl DocClient, handle: u64, page: u32) -> Result<(f32, f32)> {
    let dimensions = match client.request(DocRequest::PageInfo { handle, page })? {
        DocResponse::PageDimensions {
            width_pt,
            height_pt,
        } => {
            ensure!(
                width_pt.is_finite() && height_pt.is_finite() && width_pt > 0.0 && height_pt > 0.0,
                "invalid page dimensions"
            );
            (width_pt, height_pt)
        }
        DocResponse::Err(error) => bail!("{error}"),
        _ => bail!("unexpected PageInfo response"),
    };
    Ok(dimensions)
}

pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub data: Vec<u8>,
}
pub fn render(client: &mut impl DocClient, handle: u64, page: u32, scale: f32) -> Result<Bitmap> {
    match client.request(DocRequest::RenderPage {
        handle,
        page,
        scale,
    })? {
        DocResponse::RenderedPage {
            width,
            height,
            stride,
            data,
        } => {
            let minimum_stride = width.checked_mul(4).context("bitmap stride overflow")?;
            let expected = (stride as usize)
                .checked_mul(height as usize)
                .context("bitmap size overflow")?;
            ensure!(
                width > 0 && height > 0 && stride >= minimum_stride && data.len() == expected,
                "invalid BGRA8 bitmap"
            );
            Ok(Bitmap {
                width,
                height,
                stride,
                data,
            })
        }
        DocResponse::Err(error) => bail!("{error}"),
        _ => bail!("unexpected RenderPage response"),
    }
}
