use crate::model::{MAX_CANVAS, Raster};
pub fn image() -> Result<Raster, String> {
    let mut c = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    let img = c
        .get_image()
        .map_err(|_| "В буфере обмена нет изображения")?;
    if img.width == 0
        || img.height == 0
        || img.width > MAX_CANVAS as usize
        || img.height > MAX_CANVAS as usize
    {
        return Err("Изображение в буфере должно быть не больше 256 × 256".into());
    }
    let r = Raster {
        width: img.width as u32,
        height: img.height as u32,
        rgba: img.bytes.into_owned(),
    };
    if !r.valid() {
        return Err("Некорректное изображение в буфере".into());
    }
    Ok(r)
}
pub fn set_image(r: &Raster) -> Result<(), String> {
    arboard::Clipboard::new()
        .map_err(|e| e.to_string())?
        .set_image(arboard::ImageData {
            width: r.width as usize,
            height: r.height as usize,
            bytes: std::borrow::Cow::Borrowed(&r.rgba),
        })
        .map_err(|e| e.to_string())
}
pub fn text(s: String) -> Result<(), String> {
    arboard::Clipboard::new()
        .map_err(|e| e.to_string())?
        .set_text(s)
        .map_err(|e| e.to_string())
}
