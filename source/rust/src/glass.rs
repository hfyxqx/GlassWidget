use std::time::Instant;

use crate::win32::*;

pub struct GlassRenderer {
    aff_hwnd: HWND,

    cap_dc: HDC,
    cap_bmp: HBITMAP,
    cap_old: HGDIOBJ,
    cap_bits: *mut u32,
    cap_w: i32,
    cap_h: i32,

    low_w: i32,
    low_h: i32,
    buf_a: Vec<f32>,
    buf_b: Vec<f32>,

    fr_dc: HDC,
    fr_bmp: HBITMAP,
    fr_old: HGDIOBJ,
    fr_bits: *mut u32,
    fr_w: i32,
    fr_h: i32,

    content: Vec<u8>,
    content_w: i32,
    content_h: i32,

    geo_valid: bool,
    geo_w: i32,
    geo_h: i32,
    geo_mode: u8,
    geo_bar_x: f32,
    geo_bar_y: f32,
    geo_bar_w: f32,
    geo_bar_h: f32,
    geo_bar_r: f32,
    geo_left_x: f32,
    geo_right_x: f32,
    geo_top_y: f32,
    geo_bot_y: f32,
    geo_slant: f32,
    geo_cut: f32,
    geo_scale: f32,
    geo_edge_disp: f32,

    cov_full: Vec<f32>,
    gw: i32,
    gh: i32,
    g_nx: Vec<f32>,
    g_ny: Vec<f32>,
    g_fall: Vec<f32>,
    g_lx: Vec<f32>,
    g_ly: Vec<f32>,
    g_d: Vec<f32>,
    g_hx: Vec<f32>,
    g_hy: Vec<f32>,
    glass_rgb: Vec<f32>,
    last_env_lum: f32,
    pub panel_alpha: f32,
    pub panel_refract: f32,
    bg_time: Instant,
    bg_x: i32,
    bg_y: i32,
    bg_w: i32,
    bg_h: i32,

    start: Instant,
}

impl GlassRenderer {
    pub fn new() -> Self {
        GlassRenderer {
            aff_hwnd: std::ptr::null_mut(),
            cap_dc: std::ptr::null_mut(),
            cap_bmp: std::ptr::null_mut(),
            cap_old: std::ptr::null_mut(),
            cap_bits: std::ptr::null_mut(),
            cap_w: 0,
            cap_h: 0,
            low_w: 0,
            low_h: 0,
            buf_a: Vec::new(),
            buf_b: Vec::new(),
            fr_dc: std::ptr::null_mut(),
            fr_bmp: std::ptr::null_mut(),
            fr_old: std::ptr::null_mut(),
            fr_bits: std::ptr::null_mut(),
            fr_w: 0,
            fr_h: 0,
            content: Vec::new(),
            content_w: 0,
            content_h: 0,
            geo_valid: false,
            geo_w: 0,
            geo_h: 0,
            geo_mode: 0,
            geo_bar_x: 0.0,
            geo_bar_y: 0.0,
            geo_bar_w: 0.0,
            geo_bar_h: 0.0,
            geo_bar_r: 0.0,
            geo_left_x: 0.0,
            geo_right_x: 0.0,
            geo_top_y: 0.0,
            geo_bot_y: 0.0,
            geo_slant: 0.0,
            geo_cut: 0.0,
            geo_scale: 1.0,
            geo_edge_disp: 1.0,
            cov_full: Vec::new(),
            gw: 0,
            gh: 0,
            g_nx: Vec::new(),
            g_ny: Vec::new(),
            g_fall: Vec::new(),
            g_lx: Vec::new(),
            g_ly: Vec::new(),
            g_d: Vec::new(),
            g_hx: Vec::new(),
            g_hy: Vec::new(),
            glass_rgb: Vec::new(),
            last_env_lum: 0.0,
            panel_alpha: 0.58,
            panel_refract: 1.0,
            bg_time: Instant::now(),
            bg_x: 0,
            bg_y: 0,
            bg_w: 0,
            bg_h: 0,
            start: Instant::now(),
        }
    }

    pub fn last_env_lum(&self) -> f32 {
        self.last_env_lum
    }

    pub fn set_content(&mut self, w: i32, h: i32, bytes: Vec<u8>) {
        self.content = bytes;
        self.content_w = w;
        self.content_h = h;
    }

    pub unsafe fn move_layered(&self, x: i32, y: i32) {
        if self.fr_dc.is_null() {
            return;
        }
        self.update_layered(x, y, self.fr_w, self.fr_h);
    }

    unsafe fn update_layered(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let pt_dst = POINT { x, y };
        let size = SIZE { cx: w, cy: h };
        let pt_src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA,
        };
        UpdateLayeredWindow(
            self.aff_hwnd,
            std::ptr::null_mut(),
            &pt_dst,
            &size,
            self.fr_dc,
            &pt_src,
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
    }

    unsafe fn make_dib(w: i32, h: i32, screen: HDC) -> (HDC, HBITMAP, HGDIOBJ, *mut u32) {
        let dc = CreateCompatibleDC(screen);
        let mut bi = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &mut bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let old = SelectObject(dc, bmp);
        (dc, bmp, old, bits as *mut u32)
    }

    unsafe fn ensure_capture(&mut self, cw: i32, ch: i32) {
        if !self.cap_dc.is_null() && self.cap_w == cw && self.cap_h == ch {
            return;
        }
        if !self.cap_dc.is_null() {
            SelectObject(self.cap_dc, self.cap_old);
            DeleteObject(self.cap_bmp);
            DeleteDC(self.cap_dc);
        }
        let screen = GetDC(std::ptr::null_mut());
        let (dc, bmp, old, bits) = Self::make_dib(cw, ch, screen);
        ReleaseDC(std::ptr::null_mut(), screen);
        self.cap_dc = dc;
        self.cap_bmp = bmp;
        self.cap_old = old;
        self.cap_bits = bits;
        self.cap_w = cw;
        self.cap_h = ch;
    }

    unsafe fn ensure_frame(&mut self, w: i32, h: i32) {
        if !self.fr_dc.is_null() && self.fr_w == w && self.fr_h == h {
            return;
        }
        if !self.fr_dc.is_null() {
            SelectObject(self.fr_dc, self.fr_old);
            DeleteObject(self.fr_bmp);
            DeleteDC(self.fr_dc);
        }
        let screen = GetDC(std::ptr::null_mut());
        let (dc, bmp, old, bits) = Self::make_dib(w, h, screen);
        ReleaseDC(std::ptr::null_mut(), screen);
        self.fr_dc = dc;
        self.fr_bmp = bmp;
        self.fr_old = old;
        self.fr_bits = bits;
        self.fr_w = w;
        self.fr_h = h;
    }

    unsafe fn capture_bg(&mut self, win_x: i32, win_y: i32, pad: i32, cw: i32, ch: i32) {
        let bytes = (cw * ch * 4) as usize;
        let p = self.cap_bits as *mut u8;
        let mut i = 0;
        while i + 3 < bytes {
            *p.add(i) = 26;
            *p.add(i + 1) = 18;
            *p.add(i + 2) = 18;
            *p.add(i + 3) = 0;
            i += 4;
        }
        let cap_x = win_x - pad;
        let cap_y = win_y - pad;
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let ix0 = (cap_x).max(vx);
        let iy0 = (cap_y).max(vy);
        let ix1 = (cap_x + cw).min(vx + vw);
        let iy1 = (cap_y + ch).min(vy + vh);
        if ix1 > ix0 && iy1 > iy0 {
            let screen = GetDC(std::ptr::null_mut());
            if !self.aff_hwnd.is_null() {
                SetWindowDisplayAffinity(self.aff_hwnd, WDA_EXCLUDEFROMCAPTURE);
                // 等 DWM 应用排除状态后再抓屏，避免把上一帧自身高光烤进背景缓存
                DwmFlush();
            }
            BitBlt(
                self.cap_dc,
                ix0 - cap_x,
                iy0 - cap_y,
                ix1 - ix0,
                iy1 - iy0,
                screen,
                ix0,
                iy0,
                SRCCOPY,
            );
            if !self.aff_hwnd.is_null() {
                SetWindowDisplayAffinity(self.aff_hwnd, 0);
            }
            ReleaseDC(std::ptr::null_mut(), screen);
        }
    }

    fn blur_h(src: &[f32], dst: &mut [f32], w: i32, h: i32, r: i32) {
        let win = (2 * r + 1) as f32;
        for y in 0..h {
            let row = (y * w) as usize;
            for c in 0..3 {
                let mut sum = 0.0f32;
                for k in -r..=r {
                    let xi = k.clamp(0, w - 1) as usize;
                    sum += src[(row + xi) * 3 + c];
                }
                for x in 0..w {
                    dst[(row + x as usize) * 3 + c] = sum / win;
                    let out_i = (x - r).clamp(0, w - 1) as usize;
                    let in_i = (x + r + 1).clamp(0, w - 1) as usize;
                    sum += src[(row + in_i) * 3 + c] - src[(row + out_i) * 3 + c];
                }
            }
        }
    }

    fn blur_v(src: &[f32], dst: &mut [f32], w: i32, h: i32, r: i32) {
        let win = (2 * r + 1) as f32;
        for x in 0..w {
            for c in 0..3 {
                let mut sum = 0.0f32;
                for k in -r..=r {
                    let yi = k.clamp(0, h - 1);
                    sum += src[((yi * w + x) * 3) as usize + c];
                }
                for y in 0..h {
                    dst[((y * w + x) * 3) as usize + c] = sum / win;
                    let out_i = (y - r).clamp(0, h - 1);
                    let in_i = (y + r + 1).clamp(0, h - 1);
                    sum += src[((in_i * w + x) * 3) as usize + c]
                        - src[((out_i * w + x) * 3) as usize + c];
                }
            }
        }
    }

    fn build_low_res(&mut self, cw: i32, ch: i32, frosted: bool) {
        let lw = (cw + 3) / 4;
        let lh = (ch + 3) / 4;
        if self.low_w != lw || self.low_h != lh || self.buf_a.len() != (lw * lh * 3) as usize {
            self.low_w = lw;
            self.low_h = lh;
            self.buf_a = vec![0.0f32; (lw * lh * 3) as usize];
            self.buf_b = vec![0.0f32; (lw * lh * 3) as usize];
        }
        for ly in 0..lh {
            let y0 = ly * 4;
            let y1 = (y0 + 4).min(ch);
            for lx in 0..lw {
                let x0 = lx * 4;
                let x1 = (x0 + 4).min(cw);
                let mut sr = 0i32;
                let mut sg = 0i32;
                let mut sb = 0i32;
                let mut cnt = 0i32;
                for yy in y0..y1 {
                    let row = (yy * cw * 4) as usize;
                    for xx in x0..x1 {
                        let k = row + (xx * 4) as usize;
                        let ptr = self.cap_bits as *const u8;
                        unsafe {
                            sb += *ptr.add(k) as i32;
                            sg += *ptr.add(k + 1) as i32;
                            sr += *ptr.add(k + 2) as i32;
                        }
                        cnt += 1;
                    }
                }
                let inv = if cnt > 0 { 1.0f32 / (cnt as f32 * 255.0) } else { 0.0 };
                let j = ((ly * lw + lx) * 3) as usize;
                self.buf_a[j] = sr as f32 * inv;
                self.buf_a[j + 1] = sg as f32 * inv;
                self.buf_a[j + 2] = sb as f32 * inv;
            }
        }
        if frosted {
            // 弹窗面积大：更宽的磨砂模糊，背景化成柔和色块
            for _ in 0..6 {
                Self::blur_h(&self.buf_a, &mut self.buf_b, lw, lh, 3);
                Self::blur_v(&self.buf_b, &mut self.buf_a, lw, lh, 3);
            }
        } else {
            for _ in 0..3 {
                Self::blur_h(&self.buf_a, &mut self.buf_b, lw, lh, 1);
                Self::blur_v(&self.buf_b, &mut self.buf_a, lw, lh, 1);
            }
        }
    }

    fn sample_f(buf: &[f32], w: i32, h: i32, c: usize, qx: f32, qy: f32) -> f32 {
        let mut fx = qx - 0.5;
        let mut fy = qy - 0.5;
        if fx < 0.0 {
            fx = 0.0;
        } else if fx > (w - 1) as f32 {
            fx = (w - 1) as f32;
        }
        if fy < 0.0 {
            fy = 0.0;
        } else if fy > (h - 1) as f32 {
            fy = (h - 1) as f32;
        }
        let x0 = fx as i32;
        let y0 = fy as i32;
        let x1 = (x0 + 1).min(w - 1);
        let y1 = (y0 + 1).min(h - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let i00 = ((y0 * w + x0) * 3) as usize + c;
        let i10 = ((y0 * w + x1) * 3) as usize + c;
        let i01 = ((y1 * w + x0) * 3) as usize + c;
        let i11 = ((y1 * w + x1) * 3) as usize + c;
        let top = buf[i00] * (1.0 - tx) + buf[i10] * tx;
        let bot = buf[i01] * (1.0 - tx) + buf[i11] * tx;
        top * (1.0 - ty) + bot * ty
    }

    fn sample3(buf: &[f32], w: i32, h: i32, qx: f32, qy: f32) -> [f32; 3] {
        let mut fx = qx - 0.5;
        let mut fy = qy - 0.5;
        if fx < 0.0 {
            fx = 0.0;
        } else if fx > (w - 1) as f32 {
            fx = (w - 1) as f32;
        }
        if fy < 0.0 {
            fy = 0.0;
        } else if fy > (h - 1) as f32 {
            fy = (h - 1) as f32;
        }
        let x0 = fx as i32;
        let y0 = fy as i32;
        let x1 = (x0 + 1).min(w - 1);
        let y1 = (y0 + 1).min(h - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let w00 = (1.0 - tx) * (1.0 - ty);
        let w10 = tx * (1.0 - ty);
        let w01 = (1.0 - tx) * ty;
        let w11 = tx * ty;
        let i00 = ((y0 * w + x0) * 3) as usize;
        let i10 = ((y0 * w + x1) * 3) as usize;
        let i01 = ((y1 * w + x0) * 3) as usize;
        let i11 = ((y1 * w + x1) * 3) as usize;
        [
            buf[i00] * w00 + buf[i10] * w10 + buf[i01] * w01 + buf[i11] * w11,
            buf[i00 + 1] * w00 + buf[i10 + 1] * w10 + buf[i01 + 1] * w01 + buf[i11 + 1] * w11,
            buf[i00 + 2] * w00 + buf[i10 + 2] * w10 + buf[i01 + 2] * w01 + buf[i11 + 2] * w11,
        ]
    }

    fn fast_sin(x: f32) -> f32 {
        let k = if x >= 0.0 {
            (x * 0.159_154_94 + 0.5) as i32 as f32
        } else {
            (x * 0.159_154_94 - 0.5) as i32 as f32
        };
        let y = x - k * 6.283_185_5;
        let y2 = y * y;
        y * (1.0 + y2 * (-0.166_666_67 + y2 * (0.008_333_334 - y2 * 0.000_198_412_7)))
    }

    fn smooth01(a: f32, b: f32, x: f32) -> f32 {
        let mut t = (x - a) / (b - a);
        if t < 0.0 {
            t = 0.0;
        } else if t > 1.0 {
            t = 1.0;
        }
        t * t * (3.0 - 2.0 * t)
    }

    fn box_sdf(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> (f32, f32, f32) {
        let mut rr = r;
        if rr > hw {
            rr = hw;
        }
        if rr > hh {
            rr = hh;
        }
        if rr < 0.0 {
            rr = 0.0;
        }
        let dx = px - cx;
        let dy = py - cy;
        let qx = dx.abs() - (hw - rr);
        let qy = dy.abs() - (hh - rr);
        let sx = if dx >= 0.0 { 1.0 } else { -1.0 };
        let sy = if dy >= 0.0 { 1.0 } else { -1.0 };
        if qx > 0.0 && qy > 0.0 {
            let len = (qx * qx + qy * qy).sqrt();
            (len - rr, sx * qx / len, sy * qy / len)
        } else if qx > qy {
            (qx - rr, sx, 0.0)
        } else {
            (qy - rr, 0.0, sy)
        }
    }

    fn build_inset(
        left_x: f32,
        right_x: f32,
        top_y: f32,
        bot_y: f32,
        slant: f32,
        cut: f32,
    ) -> ([f32; 4], [f32; 4], i32) {
        let ox = [right_x, left_x, left_x, right_x];
        let oy = [top_y, top_y + slant, bot_y - slant, bot_y];
        let gx = (ox[0] + ox[1] + ox[2] + ox[3]) * 0.25;
        let gy = (oy[0] + oy[1] + oy[2] + oy[3]) * 0.25;
        let mut px = [0.0f32; 4];
        let mut py = [0.0f32; 4];
        let mut dx = [0.0f32; 4];
        let mut dy = [0.0f32; 4];
        for i in 0..4 {
            let j = (i + 1) & 3;
            let ex = ox[j] - ox[i];
            let ey = oy[j] - oy[i];
            let len = (ex * ex + ey * ey).sqrt();
            let mut nnx = -ey / len;
            let mut nny = ex / len;
            let midx = (ox[i] + ox[j]) * 0.5;
            let midy = (oy[i] + oy[j]) * 0.5;
            if nnx * (gx - midx) + nny * (gy - midy) < 0.0 {
                nnx = -nnx;
                nny = -nny;
            }
            px[i] = ox[i] + nnx * cut;
            py[i] = oy[i] + nny * cut;
            dx[i] = ex;
            dy[i] = ey;
        }
        let mut qvx = [0.0f32; 4];
        let mut qvy = [0.0f32; 4];
        for i in 0..4 {
            let j = (i + 1) & 3;
            let det = dx[i] * dy[j] - dy[i] * dx[j];
            let rx = px[j] - px[i];
            let ry = py[j] - py[i];
            let u = (rx * dy[j] - ry * dx[j]) / det;
            qvx[j] = px[i] + u * dx[i];
            qvy[j] = py[i] + u * dy[i];
        }
        let mut area2 = 0.0f32;
        for i in 0..4 {
            let j = (i + 1) & 3;
            area2 += qvx[i] * qvy[j] - qvx[j] * qvy[i];
        }
        let sign = if area2 >= 0.0 { 1 } else { -1 };
        (qvx, qvy, sign)
    }

    fn trap_sdf(px: f32, py: f32, vx: &[f32; 4], vy: &[f32; 4], sign: i32) -> (f32, f32, f32) {
        let mut best_d2 = f32::MAX;
        let mut qx_best = 0.0f32;
        let mut qy_best = 0.0f32;
        let mut inside = true;
        for i in 0..4 {
            let j = (i + 1) & 3;
            let ax = vx[i];
            let ay = vy[i];
            let bx = vx[j];
            let by = vy[j];
            let ex = bx - ax;
            let ey = by - ay;
            let cross = ex * (py - ay) - ey * (px - ax);
            if (cross * sign as f32) < 0.0 {
                inside = false;
            }
            let len2 = ex * ex + ey * ey;
            let mut t = ((px - ax) * ex + (py - ay) * ey) / len2;
            if t < 0.0 {
                t = 0.0;
            } else if t > 1.0 {
                t = 1.0;
            }
            let qx = ax + t * ex;
            let qy = ay + t * ey;
            let ddx = px - qx;
            let ddy = py - qy;
            let d2 = ddx * ddx + ddy * ddy;
            if d2 < best_d2 {
                best_d2 = d2;
                qx_best = qx;
                qy_best = qy;
            }
        }
        let dist = best_d2.sqrt();
        let sd = if inside { -dist } else { dist };
        if dist > 1e-5 {
            if inside {
                ((sd), (qx_best - px) / dist, (qy_best - py) / dist)
            } else {
                ((sd), (px - qx_best) / dist, (py - qy_best) / dist)
            }
        } else {
            (sd, 0.0, 0.0)
        }
    }

    unsafe fn ensure_geometry(
        &mut self,
        w: i32,
        h: i32,
        mode: u8,
        bar_x: f32,
        bar_y: f32,
        bar_w: f32,
        bar_h: f32,
        bar_r: f32,
        left_x: f32,
        right_x: f32,
        top_y: f32,
        bot_y: f32,
        slant: f32,
        cut: f32,
        scale: f32,
    ) {
        if self.geo_valid
            && self.geo_w == w
            && self.geo_h == h
            && self.geo_mode == mode
            && self.geo_bar_x == bar_x
            && self.geo_bar_y == bar_y
            && self.geo_bar_w == bar_w
            && self.geo_bar_h == bar_h
            && self.geo_bar_r == bar_r
            && self.geo_left_x == left_x
            && self.geo_right_x == right_x
            && self.geo_top_y == top_y
            && self.geo_bot_y == bot_y
            && self.geo_slant == slant
            && self.geo_cut == cut
            && self.geo_scale == scale
        {
            return;
        }
        self.geo_valid = true;
        self.geo_w = w;
        self.geo_h = h;
        self.geo_mode = mode;
        self.geo_bar_x = bar_x;
        self.geo_bar_y = bar_y;
        self.geo_bar_w = bar_w;
        self.geo_bar_h = bar_h;
        self.geo_bar_r = bar_r;
        self.geo_left_x = left_x;
        self.geo_right_x = right_x;
        self.geo_top_y = top_y;
        self.geo_bot_y = bot_y;
        self.geo_slant = slant;
        self.geo_cut = cut;
        self.geo_scale = scale;

        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let folded = mode == 1;
        let dialog = mode == 2 || mode == 3;
        let use_box = folded || dialog;
        let (bevel, edge_disp, bevel_h, dome_h, lens_k) = if dialog {
            (
                14.0 * scale,
                12.0 * scale,
                5.0 * scale,
                8.0 * scale,
                0.018f32,
            )
        } else if folded {
            let m = bar_w.min(bar_h);
            let bevel = (m * 0.45).max(2.0);
            (
                bevel,
                (bevel * 0.8).min(3.5),
                bevel * 0.35,
                0.8f32,
                0.005f32,
            )
        } else {
            (
                14.0 * scale,
                16.0 * scale,
                5.2 * scale,
                9.5 * scale,
                0.028f32,
            )
        };
        self.geo_edge_disp = edge_disp;

        let (qvx, qvy, poly_sign) = if use_box {
            ([0.0f32; 4], [0.0f32; 4], 1)
        } else {
            Self::build_inset(left_x, right_x, top_y, bot_y, slant, cut)
        };
        let bar_cx = bar_x + bar_w * 0.5;
        let bar_cy = bar_y + bar_h * 0.5;
        let bar_hw = bar_w * 0.5;
        let bar_hh = bar_h * 0.5;

        let n_full = (w * h) as usize;
        if self.cov_full.len() != n_full {
            self.cov_full = vec![0.0f32; n_full];
        }
        for y in 0..h {
            let py = y as f32 + 0.5;
            for x in 0..w {
                let px = x as f32 + 0.5;
                let d_shape = if use_box {
                    Self::box_sdf(px, py, bar_cx, bar_cy, bar_hw, bar_hh, bar_r).0
                } else {
                    Self::trap_sdf(px, py, &qvx, &qvy, poly_sign).0 - cut
                };
                let cov = (0.5 - d_shape).clamp(0.0, 1.0);
                self.cov_full[(y * w + x) as usize] = cov;
            }
        }

        self.gw = (w + 1) / 2;
        self.gh = (h + 1) / 2;
        let gn = (self.gw * self.gh) as usize;
        if self.g_nx.len() != gn {
            self.g_nx = vec![0.0f32; gn];
            self.g_ny = vec![0.0f32; gn];
            self.g_fall = vec![0.0f32; gn];
            self.g_lx = vec![0.0f32; gn];
            self.g_ly = vec![0.0f32; gn];
            self.g_d = vec![0.0f32; gn];
            self.g_hx = vec![0.0f32; gn];
            self.g_hy = vec![0.0f32; gn];
        }
        for gy in 0..self.gh {
            let py = (gy as f32 + 0.5) * h as f32 / self.gh as f32;
            for gx in 0..self.gw {
                let px = (gx as f32 + 0.5) * w as f32 / self.gw as f32;
                let (d_shape, nx, ny) = if use_box {
                    Self::box_sdf(px, py, bar_cx, bar_cy, bar_hw, bar_hh, bar_r)
                } else {
                    let (sd_q, nx, ny) = Self::trap_sdf(px, py, &qvx, &qvy, poly_sign);
                    (sd_q - cut, nx, ny)
                };
                let mut d = -d_shape;
                if d < 0.0 {
                    d = 0.0;
                }
                let te = (d / bevel).clamp(0.0, 1.1);
                let tm = te.min(1.0);
                let fall = (1.0 - tm) * (1.0 - tm);
                let sd = 6.0 * tm * (1.0 - tm);
                let s_bev = (bevel_h / bevel) * sd;
                let ux = (px - cx) / cx;
                let uy = (py - cy) / cy;
                let idx = (gy * self.gw + gx) as usize;
                self.g_nx[idx] = nx;
                self.g_ny[idx] = ny;
                self.g_fall[idx] = fall;
                self.g_d[idx] = d;
                self.g_lx[idx] = (px - cx) * (-lens_k);
                self.g_ly[idx] = (py - cy) * (-lens_k);
                self.g_hx[idx] = -nx * s_bev - (2.0 * dome_h / cx) * ux;
                self.g_hy[idx] = -ny * s_bev - (2.0 * dome_h / cy) * uy;
            }
        }
    }

    fn env_stats(&self, w: i32, h: i32, pad: i32) -> (f32, f32, f32) {
        let nx = 8;
        let ny = 16;
        let mut sum_l = 0.0f32;
        let mut sum_x = 0.0f32;
        let mut sum_y = 0.0f32;
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        for gy in 0..ny {
            let qyw = pad as f32 + (gy as f32 + 0.5) * h as f32 / ny as f32;
            for gx in 0..nx {
                let qxw = pad as f32 + (gx as f32 + 0.5) * w as f32 / nx as f32;
                let c = Self::sample3(&self.buf_a, self.low_w, self.low_h, qxw * 0.25, qyw * 0.25);
                let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                sum_l += l;
                sum_x += l * ((qxw - pad as f32 - cx) / cx);
                sum_y += l * ((qyw - pad as f32 - cy) / cy);
            }
        }
        let cnt = (nx * ny) as f32;
        let lum = (sum_l / cnt).clamp(0.0, 1.0);
        let (lx, ly) = if sum_l > 1e-4 {
            (
                (sum_x / sum_l * 1.1).clamp(-0.85, 0.85),
                (sum_y / sum_l * 1.1).clamp(-0.85, 0.85),
            )
        } else {
            (0.0, 0.0)
        };
        (lum, lx, ly)
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn render(
        &mut self,
        hwnd: HWND,
        win_x: i32,
        win_y: i32,
        w: i32,
        h: i32,
        folded: bool,
        bar_x: f32,
        bar_y: f32,
        bar_w: f32,
        bar_h: f32,
        bar_r: f32,
        left_x: f32,
        right_x: f32,
        top_y: f32,
        bot_y: f32,
        slant: f32,
        cut: f32,
        scale: f32,
        hover_index: i32,
        accent_rgb: u32,
    ) -> bool {
        self.render_impl(
            hwnd, win_x, win_y, w, h, if folded { 1 } else { 0 }, bar_x, bar_y, bar_w, bar_h,
            bar_r, left_x, right_x, top_y, bot_y, slant, cut, scale, hover_index, accent_rgb,
            true,
        )
    }

    /// 圆角矩形玻璃（对话框）：整窗圆角，展开面板同款深色烟玻璃
    pub unsafe fn render_dialog(
        &mut self,
        hwnd: HWND,
        win_x: i32,
        win_y: i32,
        w: i32,
        h: i32,
        radius: f32,
        scale: f32,
    ) -> bool {
        self.render_impl(
            hwnd, win_x, win_y, w, h, 2, 0.0, 0.0, w as f32, h as f32, radius, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0, scale, -1, 0, true,
        )
    }

    /// 圆角玻璃面板（桌面格子）：沿用悬浮窗主玻璃的透明度与折射质感
    pub unsafe fn render_panel(
        &mut self,
        hwnd: HWND,
        win_x: i32,
        win_y: i32,
        w: i32,
        h: i32,
        radius: f32,
        scale: f32,
    ) -> bool {
        self.render_impl(
            hwnd, win_x, win_y, w, h, 3, 0.0, 0.0, w as f32, h as f32, radius, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0, scale, -1, 0, true,
        )
    }

    /// 圆角玻璃面板（复用已抓取的背景，不按时间重新抓屏）：用于标签拖动等高频内容动画，避免抓屏隐藏造成闪烁
    pub unsafe fn render_panel_cached(
        &mut self,
        hwnd: HWND,
        win_x: i32,
        win_y: i32,
        w: i32,
        h: i32,
        radius: f32,
        scale: f32,
    ) -> bool {
        self.render_impl(
            hwnd, win_x, win_y, w, h, 3, 0.0, 0.0, w as f32, h as f32, radius, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0, scale, -1, 0, false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_impl(
        &mut self,
        hwnd: HWND,
        win_x: i32,
        win_y: i32,
        w: i32,
        h: i32,
        mode: u8,
        bar_x: f32,
        bar_y: f32,
        bar_w: f32,
        bar_h: f32,
        bar_r: f32,
        left_x: f32,
        right_x: f32,
        top_y: f32,
        bot_y: f32,
        slant: f32,
        cut: f32,
        scale: f32,
        hover_index: i32,
        accent_rgb: u32,
        allow_capture: bool,
    ) -> bool {
        if w <= 0 || h <= 0 {
            return false;
        }
        let folded = mode == 1;
        let dialog = mode == 2;
        let panel = mode == 3;
        let rounded = dialog || panel;
        if self.aff_hwnd != hwnd {
            self.aff_hwnd = hwnd;
        }
        let pad = (24.0 * scale as f64).ceil() as i32;
        let cw = w + 2 * pad;
        let ch = h + 2 * pad;
        self.ensure_capture(cw, ch);
        self.ensure_frame(w, h);
        self.ensure_geometry(
            w, h, mode, bar_x, bar_y, bar_w, bar_h, bar_r, left_x, right_x, top_y, bot_y,
            slant, cut, scale,
        );
        // 背景抓屏约 10fps 缓存：既保持玻璃更新，又尽量减少"抓屏瞬间隐藏"的占空比
        let cap_ms = if rounded { 150 } else { 400 };
        let need_cap = self.bg_w != cw
            || self.bg_h != ch
            || self.bg_x != win_x
            || self.bg_y != win_y
            || (allow_capture
                && hover_index < 0
                && self.bg_time.elapsed().as_millis() >= cap_ms);
        if need_cap {
            self.capture_bg(win_x, win_y, pad, cw, ch);
            self.build_low_res(cw, ch, rounded);
            self.bg_time = Instant::now();
            self.bg_x = win_x;
            self.bg_y = win_y;
            self.bg_w = cw;
            self.bg_h = ch;
        }

        let n = (w * h) as usize;
        let fr = self.fr_bits as *mut u8;
        std::ptr::write_bytes(fr, 0, n * 4);

        let (env_lum, env_lx, env_ly) = self.env_stats(w, h, pad);
        self.last_env_lum = env_lum;
        let env_hx = env_lx * 0.85;
        let env_hy = env_ly * 0.85;
        let env_hlen = (env_hx * env_hx + env_hy * env_hy + 1.0).sqrt();
        let env_gain = 0.015 + 0.06 * env_lum;
        let t = self.start.elapsed().as_secs_f32();

        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let acc_r = ((accent_rgb >> 16) & 0xFF) as f32 / 255.0;
        let acc_g = ((accent_rgb >> 8) & 0xFF) as f32 / 255.0;
        let acc_b = (accent_rgb & 0xFF) as f32 / 255.0;
        let slice_h = (bot_y - top_y) * 0.25;
        let padf = pad as f32;
        let rdist = 15.0 * scale;
        let glow_scale = 6.0 * scale;
        let disp_r = if folded { 1.07 } else { 1.16 };
        let disp_b = if folded { 0.93 } else { 0.84 };
        let wave_amp = if folded || rounded { 0.0 } else { 0.03 };
        let gw = self.gw;
        let gh = self.gh;
        if self.glass_rgb.len() != (gw * gh * 3) as usize {
            self.glass_rgb = vec![0.0f32; (gw * gh * 3) as usize];
        }
        let edge_disp = self.geo_edge_disp;

        for gy in 0..gh {
            let py = (gy as f32 + 0.5) * h as f32 / gh as f32;
            for gx in 0..gw {
                let px = (gx as f32 + 0.5) * w as f32 / gw as f32;
                let idx = (gy * gw + gx) as usize;
                let nx = self.g_nx[idx];
                let ny = self.g_ny[idx];
                let fall = self.g_fall[idx];
                let d = self.g_d[idx];
                let disp = edge_disp * fall;
                let mut ox = nx * disp;
                let mut oy = ny * disp;
                if wave_amp > 0.0 {
                    let ripple = Self::fast_sin(px * 0.03 + py * 0.02 - t * 1.2) * 1.6 * fall;
                    ox += -ny * ripple;
                    oy += nx * ripple;
                }
                if panel {
                    let k = self.panel_refract;
                    ox *= k;
                    oy *= k;
                }
                let lx = self.g_lx[idx];
                let ly = self.g_ly[idx];
                let bxw = px + padf;
                let byw = py + padf;
                let mut cr = Self::sample_f(
                    &self.buf_a,
                    self.low_w,
                    self.low_h,
                    0,
                    (bxw + ox * disp_r + lx * disp_r) * 0.25,
                    (byw + oy * disp_r + ly * disp_r) * 0.25,
                );
                let mut cg = Self::sample_f(
                    &self.buf_a,
                    self.low_w,
                    self.low_h,
                    1,
                    (bxw + ox + lx) * 0.25,
                    (byw + oy + ly) * 0.25,
                );
                let mut cb = Self::sample_f(
                    &self.buf_a,
                    self.low_w,
                    self.low_h,
                    2,
                    (bxw + ox * disp_b + lx * disp_b) * 0.25,
                    (byw + oy * disp_b + ly * disp_b) * 0.25,
                );

                cr *= 0.975;
                cg *= 1.0;
                cb *= 1.035;
                let lum = 0.2126 * cr + 0.7152 * cg + 0.0722 * cb;
                cr = (lum + (cr - lum) * 1.12).clamp(0.0, 1.0);
                cg = (lum + (cg - lum) * 1.12).clamp(0.0, 1.0);
                cb = (lum + (cb - lum) * 1.12).clamp(0.0, 1.0);
                if folded {
                    cr = (cr * 0.60 + 0.30).clamp(0.0, 1.0);
                    cg = (cg * 0.60 + 0.30).clamp(0.0, 1.0);
                    cb = (cb * 0.62 + 0.31).clamp(0.0, 1.0);
                } else if dialog {
                    // 弹窗框：比按钮更实一点（通透但不飘），保持清透不发灰
                    cr = (cr * 0.91 + 0.008).clamp(0.0, 1.0);
                    cg = (cg * 0.91 + 0.010).clamp(0.0, 1.0);
                    cb = (cb * 0.93 + 0.016).clamp(0.0, 1.0);
                } else if panel {
                    // 桌面格子：清透中性，不改色调、不加蓝偏，尽量保留桌面背景折射
                    cr = (cr * 0.90 + 0.010).clamp(0.0, 1.0);
                    cg = (cg * 0.90 + 0.010).clamp(0.0, 1.0);
                    cb = (cb * 0.90 + 0.012).clamp(0.0, 1.0);
                } else {
                    cr = (cr * 0.74 + 0.016).clamp(0.0, 1.0);
                    cg = (cg * 0.74 + 0.020).clamp(0.0, 1.0);
                    cb = (cb * 0.78 + 0.038).clamp(0.0, 1.0);
                }
                let film = if dialog {
                    0.012
                } else if panel {
                    0.015
                } else {
                    0.025
                };
                cr += (1.0 - cr) * film;
                cg += (1.0 - cg) * film;
                cb += (1.0 - cb) * film;

                let mut hx = self.g_hx[idx];
                let mut hy = self.g_hy[idx];
                if wave_amp > 0.0 {
                    let w1 = Self::fast_sin(px * 0.03 + t * 0.6);
                    let w2 = Self::fast_sin(py * 0.025 - t * 0.5 + 1.3);
                    hx += wave_amp * w1;
                    hy += wave_amp * w2;
                }
                let inv = 1.0 / (hx * hx + hy * hy + 1.0).sqrt();
                let nx3 = -hx * inv;
                let ny3 = -hy * inv;
                let nz = inv;

                if !folded && hover_index >= 0 {
                    let s_top = top_y + hover_index as f32 * slice_h;
                    let s_bot = s_top + slice_h;
                    let vf = Self::smooth01(s_top - 10.0, s_top + 10.0, py)
                        * (1.0 - Self::smooth01(s_bot - 10.0, s_bot + 10.0, py));
                    if vf > 0.0 {
                        let mut tyy = (py - s_top) / slice_h;
                        if tyy < 0.0 {
                            tyy = 0.0;
                        } else if tyy > 1.0 {
                            tyy = 1.0;
                        }
                        let acc_a = (0.27 - 0.13 * tyy) * vf;
                        cr = cr * (1.0 - acc_a) + acc_r * acc_a;
                        cg = cg * (1.0 - acc_a) + acc_g * acc_a;
                        cb = cb * (1.0 - acc_a) + acc_b * acc_a;
                        let cxr = (px - (left_x + right_x) * 0.5) / ((right_x - left_x) * 0.5);
                        let bloom = (-cxr * cxr * 2.2).exp() * vf * 0.10;
                        let br = acc_r * 0.35 + 0.65;
                        let bgc = acc_g * 0.35 + 0.65;
                        let bb = acc_b * 0.35 + 0.65;
                        cr = cr * (1.0 - bloom) + br * bloom;
                        cg = cg * (1.0 - bloom) + bgc * bloom;
                        cb = cb * (1.0 - bloom) + bb * bloom;
                        let glow = (-d / glow_scale).exp() * vf * 0.30;
                        cr = (cr + acc_r * glow).clamp(0.0, 1.0);
                        cg = (cg + acc_g * glow).clamp(0.0, 1.0);
                        cb = (cb + acc_b * glow).clamp(0.0, 1.0);
                    }
                }

                let g0 = (1.0 - nz).max(0.0);
                let g15 = g0 * g0.sqrt();
                let rx = 2.0 * nz * nx3;
                let ry = 2.0 * nz * ny3;
                let rf = Self::sample3(
                    &self.buf_a,
                    self.low_w,
                    self.low_h,
                    (bxw + rx * rdist) * 0.25,
                    (byw + ry * rdist) * 0.25,
                );
                let fres = if folded {
                    0.04 + 0.45 * g15
                } else if dialog {
                    0.04 + 0.70 * g15
                } else if panel {
                    0.04 + 0.52 * g15
                } else {
                    0.05 + 0.75 * g15
                };
                let ndb = ((nx3 * env_hx + ny3 * env_hy + nz) / env_hlen).max(0.0);
                let nb2 = ndb * ndb;
                let nb6 = nb2 * nb2 * nb2;
                let sheen = nb6 * env_gain;
                let energy = (fres + sheen).min(0.9);
                cr = (cr + rf[0] * energy).clamp(0.0, 1.0);
                cg = (cg + rf[1] * energy).clamp(0.0, 1.0);
                cb = (cb + rf[2] * energy).clamp(0.0, 1.0);

                self.glass_rgb[idx * 3] = cr;
                self.glass_rgb[idx * 3 + 1] = cg;
                self.glass_rgb[idx * 3 + 2] = cb;
            }
        }

        let glass_alpha = if folded {
            0.92f32
        } else if dialog {
            0.975f32
        } else if panel {
            self.panel_alpha
        } else {
            0.95f32
        };
        let has_content = !folded && self.content_w == w && self.content_h == h && !self.content.is_empty();
        for y in 0..h {
            let gyc = (y as f32 + 0.5) * gh as f32 / h as f32;
            for x in 0..w {
                let fi = (y * w + x) as usize;
                let mut cov = self.cov_full[fi];
                if cov <= 0.0 {
                    continue;
                }
                if cov > 1.0 {
                    cov = 1.0;
                }
                let gxc = (x as f32 + 0.5) * gw as f32 / w as f32;
                let mut gcol = Self::sample3(&self.glass_rgb, gw, gh, gxc, gyc);
                let mut pa = glass_alpha;
                if panel {
                    // 立体边缘光感：上/左受光高光 + 下/右暗边 + 内圈柔光，让格子边界在任意壁纸上都清晰可辨
                    let px = x as f32 + 0.5;
                    let py = y as f32 + 0.5;
                    let (sd, nx, ny) = Self::box_sdf(
                        px,
                        py,
                        w as f32 * 0.5,
                        h as f32 * 0.5,
                        w as f32 * 0.5,
                        h as f32 * 0.5,
                        self.geo_bar_r,
                    );
                    let d_in = (-sd).max(0.0);
                    let rim_w = (2.4 * scale).max(1.5);
                    let rim = (1.0 - (d_in / rim_w).clamp(0.0, 1.0)).powi(2);
                    let soft_w = (9.0 * scale).max(3.0);
                    let soft = (1.0 - (d_in / soft_w).clamp(0.0, 1.0)).powi(2);
                    let facing = ((-nx * 0.55) + (-ny * 0.65)) / 0.8505;
                    let lit = facing.max(0.0);
                    let dark = (-facing).max(0.0);
                    // 受光侧（上/左）强高光，背光侧（下/右）暗边，形成倒角立体感
                    let hi = rim * (0.10 + 1.10 * lit) + soft * (0.03 + 0.18 * lit);
                    gcol[0] = (gcol[0] + (1.0 - gcol[0]) * (hi * 0.97)).clamp(0.0, 1.0);
                    gcol[1] = (gcol[1] + (1.0 - gcol[1]) * (hi * 0.985)).clamp(0.0, 1.0);
                    gcol[2] = (gcol[2] + (1.0 - gcol[2]) * hi).clamp(0.0, 1.0);
                    let lo = rim * (0.08 + 0.56 * dark) + soft * (0.05 + 0.16 * dark);
                    let keep = (1.0 - lo).clamp(0.0, 1.0);
                    gcol[0] *= keep;
                    gcol[1] *= keep;
                    gcol[2] *= keep;
                    // 边缘局部提高不透明度：高光/暗边才不会被 0.58 的透明底冲淡
                    let edge_a = (rim * (0.55 + 0.45 * lit.max(dark))).clamp(0.0, 1.0);
                    pa = glass_alpha + (1.0 - glass_alpha) * edge_a * 0.92;
                }
                if dialog {
                    // 极细磨砂颗粒
                    let mut hs = (x as u32)
                        .wrapping_mul(374_761_393)
                        .wrapping_add((y as u32).wrapping_mul(668_265_263));
                    hs = (hs ^ (hs >> 13)).wrapping_mul(1_274_126_177);
                    let n = ((hs >> 24) as f32 / 255.0 - 0.5) * 0.008;
                    gcol[0] = (gcol[0] + n).clamp(0.0, 1.0);
                    gcol[1] = (gcol[1] + n).clamp(0.0, 1.0);
                    gcol[2] = (gcol[2] + n).clamp(0.0, 1.0);
                }
                let ga = cov * pa;
                let mut gp_r = (gcol[0] * ga * 255.0 + 0.5) as i32;
                let mut gp_g = (gcol[1] * ga * 255.0 + 0.5) as i32;
                let mut gp_b = (gcol[2] * ga * 255.0 + 0.5) as i32;
                let mut gp_a = (ga * 255.0 + 0.5) as i32;
                if has_content {
                    let ci = fi * 4;
                    let ca = self.content[ci + 3] as i32;
                    if ca > 0 {
                        let c_b = self.content[ci] as i32;
                        let c_g = self.content[ci + 1] as i32;
                        let c_r = self.content[ci + 2] as i32;
                        let inva = 255 - ca;
                        gp_r = c_r + (gp_r * inva + 127) / 255;
                        gp_g = c_g + (gp_g * inva + 127) / 255;
                        gp_b = c_b + (gp_b * inva + 127) / 255;
                        gp_a = ca + (gp_a * inva + 127) / 255;
                    }
                }
                let fo = fi * 4;
                *fr.add(fo) = gp_b.clamp(0, 255) as u8;
                *fr.add(fo + 1) = gp_g.clamp(0, 255) as u8;
                *fr.add(fo + 2) = gp_r.clamp(0, 255) as u8;
                *fr.add(fo + 3) = gp_a.clamp(0, 255) as u8;
            }
        }

        self.update_layered(win_x, win_y, w, h)
    }
}

impl Drop for GlassRenderer {
    fn drop(&mut self) {
        unsafe {
            if !self.cap_dc.is_null() {
                SelectObject(self.cap_dc, self.cap_old);
                DeleteObject(self.cap_bmp);
                DeleteDC(self.cap_dc);
            }
            if !self.fr_dc.is_null() {
                SelectObject(self.fr_dc, self.fr_old);
                DeleteObject(self.fr_bmp);
                DeleteDC(self.fr_dc);
            }
        }
    }
}
