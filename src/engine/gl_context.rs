use std::ffi::{c_void, CString};
use std::ptr;
use std::sync::Arc;

use glow::HasContext;
use khronos_egl as egl;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::platform::x11::{ActiveEventLoopExtX11, WindowAttributesExtX11};
use winit::window::Window;
use x11_dl::glx;
use x11_dl::xlib;

/// Wraps a `winit::Window` together with its hardware/software OpenGL 3.3 Core context.
pub struct GlWindowContext {
    pub window: Arc<Window>,
    pub gl: Arc<glow::Context>,
    backend: GlBackend,
}

enum GlBackend {
    Glx {
        _xlib: xlib::Xlib,
        glx: glx::Glx,
        display: *mut xlib::Display,
        drawable: x11_dl::glx::GLXDrawable,
        context: x11_dl::glx::GLXContext,
    },
    Egl {
        egl: egl::DynamicInstance<egl::EGL1_4>,
        _wl_egl_lib: Option<libloading::Library>,
        wl_egl_window: *mut c_void,
        wl_egl_resize: Option<unsafe extern "C" fn(*mut c_void, i32, i32, i32, i32)>,
        wl_egl_destroy: Option<unsafe extern "C" fn(*mut c_void)>,
        display: egl::Display,
        surface: egl::Surface,
        context: egl::Context,
    },
}

impl GlWindowContext {
    /// Creates the `winit` window and initializes an OpenGL 3.3+ Core Profile context
    /// on X11 (GLX with visual ID matching) or Wayland (EGL + `libwayland-egl.so.1`).
    pub fn create(
        event_loop: &ActiveEventLoop,
        title: &str,
        width: u32,
        height: u32,
        visible: bool,
    ) -> Result<Self, String> {
        if event_loop.is_x11() {
            Self::create_glx(event_loop, title, width, height, visible)
        } else {
            Self::create_egl_wayland(event_loop, title, width, height, visible)
        }
    }

    fn create_glx(
        event_loop: &ActiveEventLoop,
        title: &str,
        width: u32,
        height: u32,
        visible: bool,
    ) -> Result<Self, String> {
        let xlib_api =
            xlib::Xlib::open().map_err(|e| format!("Failed to open libX11 via x11-dl: {e:?}"))?;
        let glx_api =
            glx::Glx::open().map_err(|e| format!("Failed to open libGL/GLX via x11-dl: {e:?}"))?;

        let raw_disp = event_loop
            .display_handle()
            .map_err(|e| format!("No display handle: {e}"))?
            .as_raw();
        let (x_display, screen) = match raw_disp {
            RawDisplayHandle::Xlib(h) => {
                let d = h
                    .display
                    .ok_or_else(|| "XlibDisplayHandle has null display".to_string())?
                    .as_ptr() as *mut xlib::Display;
                (d, h.screen)
            }
            other => {
                return Err(format!(
                    "Expected Xlib display handle on X11 backend, got {other:?}"
                ));
            }
        };

        // Pick a matching GLXFBConfig before creating the window so winit uses the exact XVisualID.
        let fb_configs_to_try: [&[i32]; 2] = [
            &[
                glx::GLX_X_RENDERABLE,
                1,
                glx::GLX_DRAWABLE_TYPE,
                glx::GLX_WINDOW_BIT,
                glx::GLX_RENDER_TYPE,
                glx::GLX_RGBA_BIT,
                glx::GLX_X_VISUAL_TYPE,
                glx::GLX_TRUE_COLOR,
                glx::GLX_RED_SIZE,
                8,
                glx::GLX_GREEN_SIZE,
                8,
                glx::GLX_BLUE_SIZE,
                8,
                glx::GLX_ALPHA_SIZE,
                8,
                glx::GLX_DEPTH_SIZE,
                24,
                glx::GLX_STENCIL_SIZE,
                8,
                glx::GLX_DOUBLEBUFFER,
                1,
                0,
            ],
            &[
                glx::GLX_X_RENDERABLE,
                1,
                glx::GLX_DRAWABLE_TYPE,
                glx::GLX_WINDOW_BIT,
                glx::GLX_RENDER_TYPE,
                glx::GLX_RGBA_BIT,
                glx::GLX_RED_SIZE,
                8,
                glx::GLX_GREEN_SIZE,
                8,
                glx::GLX_BLUE_SIZE,
                8,
                glx::GLX_DEPTH_SIZE,
                24,
                glx::GLX_DOUBLEBUFFER,
                1,
                0,
            ],
        ];

        let mut chosen_cfg: glx::GLXFBConfig = ptr::null_mut();
        for attrs in fb_configs_to_try {
            let mut count = 0;
            let cfgs = unsafe { (glx_api.glXChooseFBConfig)(x_display, screen, attrs.as_ptr(), &mut count) };
            if !cfgs.is_null() && count > 0 {
                chosen_cfg = unsafe { *cfgs };
                unsafe { (xlib_api.XFree)(cfgs as *mut c_void) };
                break;
            }
            if !cfgs.is_null() {
                unsafe { (xlib_api.XFree)(cfgs as *mut c_void) };
            }
        }

        if chosen_cfg.is_null() {
            return Err("glXChooseFBConfig returned no suitable RGBA + Depth config".to_string());
        }

        let visual_info = unsafe { (glx_api.glXGetVisualFromFBConfig)(x_display, chosen_cfg) };
        if visual_info.is_null() {
            return Err("glXGetVisualFromFBConfig returned null".to_string());
        }
        let visual_id = unsafe { (*visual_info).visualid as u32 };
        unsafe { (xlib_api.XFree)(visual_info as *mut c_void) };

        let win_attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(width as f64, height as f64))
            .with_visible(visible)
            .with_x11_visual(visual_id);

        let window = Arc::new(
            event_loop
                .create_window(win_attrs)
                .map_err(|e| format!("Failed to create winit X11 window: {e}"))?,
        );

        let raw_win = window
            .window_handle()
            .map_err(|e| format!("No window handle: {e}"))?
            .as_raw();
        let x_window = match raw_win {
            RawWindowHandle::Xlib(h) => h.window,
            other => return Err(format!("Expected Xlib window handle, got {other:?}")),
        };

        // Try glXCreateContextAttribsARB for OpenGL 3.3 Core Profile.
        type GlxCreateContextAttribsArb = unsafe extern "C" fn(
            *mut xlib::Display,
            glx::GLXFBConfig,
            glx::GLXContext,
            i32,
            *const i32,
        ) -> glx::GLXContext;

        let proc_name = CString::new("glXCreateContextAttribsARB").unwrap();
        let create_attribs_ptr =
            unsafe { (glx_api.glXGetProcAddressARB)(proc_name.as_ptr() as *const u8) };

        let mut glx_ctx: glx::GLXContext = ptr::null_mut();
        if let Some(func) = create_attribs_ptr {
            let create_attribs: GlxCreateContextAttribsArb =
                unsafe { std::mem::transmute(func) };
            // GLX_CONTEXT_MAJOR_VERSION_ARB = 0x2091
            // GLX_CONTEXT_MINOR_VERSION_ARB = 0x2092
            // GLX_CONTEXT_PROFILE_MASK_ARB  = 0x9126
            // GLX_CONTEXT_CORE_PROFILE_BIT_ARB = 0x0001
            let ctx_attrs = [
                0x2091, 3,
                0x2092, 3,
                0x9126, 0x0001,
                0,
            ];
            glx_ctx = unsafe {
                create_attribs(x_display, chosen_cfg, ptr::null_mut(), 1, ctx_attrs.as_ptr())
            };
        }

        if glx_ctx.is_null() {
            // Fallback to glXCreateNewContext (GLX 1.3+)
            glx_ctx = unsafe {
                (glx_api.glXCreateNewContext)(
                    x_display,
                    chosen_cfg,
                    glx::GLX_RGBA_TYPE,
                    ptr::null_mut(),
                    1,
                )
            };
        }

        if glx_ctx.is_null() {
            return Err("Failed to create GLX OpenGL context".to_string());
        }

        let ok = unsafe { (glx_api.glXMakeCurrent)(x_display, x_window, glx_ctx) };
        if ok == 0 {
            unsafe { (glx_api.glXDestroyContext)(x_display, glx_ctx) };
            return Err("glXMakeCurrent failed".to_string());
        }

        // Enable VSync if available (best effort).
        unsafe {
            let ext_name = CString::new("glXSwapIntervalEXT").unwrap();
            if let Some(f) = (glx_api.glXGetProcAddressARB)(ext_name.as_ptr() as *const u8) {
                let swap_ext: unsafe extern "C" fn(*mut xlib::Display, glx::GLXDrawable, i32) =
                    std::mem::transmute(f);
                swap_ext(x_display, x_window, 1);
            } else {
                let sgi_name = CString::new("glXSwapIntervalSGI").unwrap();
                if let Some(f) = (glx_api.glXGetProcAddressARB)(sgi_name.as_ptr() as *const u8) {
                    let swap_sgi: unsafe extern "C" fn(i32) -> i32 = std::mem::transmute(f);
                    let _ = swap_sgi(1);
                }
            }
        }

        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                let Ok(cname) = CString::new(name) else {
                    return ptr::null();
                };
                match (glx_api.glXGetProcAddressARB)(cname.as_ptr() as *const u8) {
                    Some(fp) => fp as *const c_void,
                    None => ptr::null(),
                }
            })
        };

        log_gl_info(&gl);

        Ok(Self {
            window,
            gl: Arc::new(gl),
            backend: GlBackend::Glx {
                _xlib: xlib_api,
                glx: glx_api,
                display: x_display,
                drawable: x_window,
                context: glx_ctx,
            },
        })
    }

    fn create_egl_wayland(
        event_loop: &ActiveEventLoop,
        title: &str,
        width: u32,
        height: u32,
        visible: bool,
    ) -> Result<Self, String> {
        let egl_lib = unsafe { libloading::Library::new("libEGL.so.1") }
            .map_err(|e| format!("Failed to load libEGL.so.1: {e}"))?;
        let egl = unsafe { egl::DynamicInstance::<egl::EGL1_4>::load_required_from(egl_lib) }
            .map_err(|e| format!("Failed to load EGL 1.4 symbols: {e}"))?;

        let wl_egl_lib = unsafe { libloading::Library::new("libwayland-egl.so.1") }
            .map_err(|e| format!("Failed to load libwayland-egl.so.1: {e}"))?;

        type WlEglCreateFn = unsafe extern "C" fn(*mut c_void, i32, i32) -> *mut c_void;
        type WlEglResizeFn = unsafe extern "C" fn(*mut c_void, i32, i32, i32, i32);
        type WlEglDestroyFn = unsafe extern "C" fn(*mut c_void);

        let wl_egl_create: WlEglCreateFn = unsafe {
            *wl_egl_lib
                .get::<WlEglCreateFn>(b"wl_egl_window_create\0")
                .map_err(|e| format!("wl_egl_window_create missing: {e}"))?
        };
        let wl_egl_resize: WlEglResizeFn = unsafe {
            *wl_egl_lib
                .get::<WlEglResizeFn>(b"wl_egl_window_resize\0")
                .map_err(|e| format!("wl_egl_window_resize missing: {e}"))?
        };
        let wl_egl_destroy: WlEglDestroyFn = unsafe {
            *wl_egl_lib
                .get::<WlEglDestroyFn>(b"wl_egl_window_destroy\0")
                .map_err(|e| format!("wl_egl_window_destroy missing: {e}"))?
        };

        let raw_disp = event_loop
            .display_handle()
            .map_err(|e| format!("No display handle: {e}"))?
            .as_raw();
        let wl_disp = match raw_disp {
            RawDisplayHandle::Wayland(h) => h.display.as_ptr(),
            other => return Err(format!("Expected Wayland display handle, got {other:?}")),
        };

        let win_attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(width as f64, height as f64))
            .with_visible(visible);
        let window = Arc::new(
            event_loop
                .create_window(win_attrs)
                .map_err(|e| format!("Failed to create winit Wayland window: {e}"))?,
        );

        let raw_win = window
            .window_handle()
            .map_err(|e| format!("No window handle: {e}"))?
            .as_raw();
        let wl_surface = match raw_win {
            RawWindowHandle::Wayland(h) => h.surface.as_ptr(),
            other => return Err(format!("Expected Wayland window handle, got {other:?}")),
        };

        let display = unsafe { egl.get_display(wl_disp) }
            .ok_or_else(|| "eglGetDisplay(wl_display) returned None".to_string())?;
        egl.initialize(display)
            .map_err(|e| format!("eglInitialize failed: {e}"))?;
        egl.bind_api(egl::OPENGL_API)
            .map_err(|e| format!("eglBindAPI(OPENGL_API) failed: {e}"))?;

        let cfg_attrs = [
            egl::SURFACE_TYPE,
            egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_BIT,
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::DEPTH_SIZE,
            24,
            egl::STENCIL_SIZE,
            8,
            egl::NONE,
        ];
        let config = egl
            .choose_first_config(display, &cfg_attrs)
            .map_err(|e| format!("eglChooseConfig failed: {e}"))?
            .ok_or_else(|| "No matching EGL config found".to_string())?;

        // EGL_CONTEXT_MAJOR_VERSION = 0x3098, MINOR = 0x30FB, PROFILE_MASK = 0x30FD, CORE_BIT = 0x0001
        let ctx_attrs = [
            0x3098, 3,
            0x30FB, 3,
            0x30FD, 0x0001,
            egl::NONE,
        ];
        let context = egl
            .create_context(display, config, None, &ctx_attrs)
            .map_err(|e| format!("eglCreateContext failed: {e}"))?;

        let phys = window.inner_size();
        let wl_egl_window =
            unsafe { wl_egl_create(wl_surface, phys.width.max(1) as i32, phys.height.max(1) as i32) };
        if wl_egl_window.is_null() {
            return Err("wl_egl_window_create returned null".to_string());
        }

        let surface = unsafe { egl.create_window_surface(display, config, wl_egl_window, None) }
            .map_err(|e| format!("eglCreateWindowSurface failed: {e}"))?;

        egl.make_current(display, Some(surface), Some(surface), Some(context))
            .map_err(|e| format!("eglMakeCurrent failed: {e}"))?;
        let _ = egl.swap_interval(display, 1);

        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                egl.get_proc_address(name)
                    .map_or(ptr::null(), |f| f as *const c_void)
            })
        };

        log_gl_info(&gl);

        Ok(Self {
            window,
            gl: Arc::new(gl),
            backend: GlBackend::Egl {
                egl,
                _wl_egl_lib: Some(wl_egl_lib),
                wl_egl_window,
                wl_egl_resize: Some(wl_egl_resize),
                wl_egl_destroy: Some(wl_egl_destroy),
                display,
                surface,
                context,
            },
        })
    }

    pub fn resize(&self, width: u32, height: u32) {
        if let GlBackend::Egl {
            wl_egl_window,
            wl_egl_resize: Some(resize_fn),
            ..
        } = &self.backend
        {
            if !wl_egl_window.is_null() {
                unsafe {
                    resize_fn(*wl_egl_window, width.max(1) as i32, height.max(1) as i32, 0, 0)
                };
            }
        }
    }

    pub fn swap_buffers(&self) {
        match &self.backend {
            GlBackend::Glx {
                glx,
                display,
                drawable,
                ..
            } => unsafe {
                (glx.glXSwapBuffers)(*display, *drawable);
            },
            GlBackend::Egl {
                egl,
                display,
                surface,
                ..
            } => {
                let _ = egl.swap_buffers(*display, *surface);
            }
        }
    }
}

impl Drop for GlWindowContext {
    fn drop(&mut self) {
        match &self.backend {
            GlBackend::Glx {
                glx,
                display,
                context,
                ..
            } => unsafe {
                (glx.glXMakeCurrent)(*display, 0, ptr::null_mut());
                (glx.glXDestroyContext)(*display, *context);
            },
            GlBackend::Egl {
                egl,
                wl_egl_window,
                wl_egl_destroy,
                display,
                surface,
                context,
                ..
            } => {
                let _ = egl.make_current(*display, None, None, None);
                let _ = egl.destroy_surface(*display, *surface);
                let _ = egl.destroy_context(*display, *context);
                let _ = egl.terminate(*display);
                if let Some(destroy_fn) = wl_egl_destroy {
                    if !wl_egl_window.is_null() {
                        unsafe { destroy_fn(*wl_egl_window) };
                    }
                }
            }
        }
    }
}

fn log_gl_info(gl: &glow::Context) {
    unsafe {
        let vendor = gl.get_parameter_string(glow::VENDOR);
        let renderer = gl.get_parameter_string(glow::RENDERER);
        let version = gl.get_parameter_string(glow::VERSION);
        eprintln!("[OpenGL] Vendor: {vendor} | Renderer: {renderer} | Version: {version}");
    }
}
