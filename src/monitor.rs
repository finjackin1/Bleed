//! Acha o monitor da fita pelo tamanho físico (27") e vigia se ele está ligado.
//! Fora da área de trabalho (Win+P, cabo solto) o Windows avisa. Desligado no botão, muitos continuam na área de trabalho:
//! aí só perguntando ao próprio monitor pelo cabo (DDC/CI), numa thread à parte porque ele demora a responder.
use crate::{AVISO, CreateEventW, GetProcAddress, H, LoadLibraryW, SEMPRE, SetEvent, WaitForSingleObject};
use core::{mem::{size_of, transmute, zeroed}, ptr::{null, null_mut}, sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering::SeqCst}};
use cor::edid::{self, Energia, Estado};

/// Os monitores mudaram: escolher de novo.
pub static MUDOU: AtomicBool = AtomicBool::new(true);
/// O que o próprio monitor diz. Sem resposta, vale ligado.
pub static LIGADO: AtomicBool = AtomicBool::new(true);
static ALVO: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
static VEZ: AtomicU32 = AtomicU32::new(0);
static VIGIAR: AtomicBool = AtomicBool::new(false);
static ACORDA: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());

#[repr(C)] struct Info { tam: u32, tela: [i32; 4], util: [i32; 4], principal: u32, nome: [u16; 32] }
#[repr(C)] struct Aparelho { tam: u32, nome: [u16; 32], texto: [u16; 128], estado: u32, id: [u16; 128], chave: [u16; 128] }
#[repr(C, packed)] struct Fisico { h: H, texto: [u16; 128] }
const _: () = assert!(size_of::<Info>() == 104 && size_of::<Aparelho>() == 840 && size_of::<Fisico>() == 264);

type Cada = unsafe extern "system" fn(H, H, H, *mut Escolha) -> i32;
#[link(name = "user32")] unsafe extern "system" {
    fn EnumDisplayMonitors(dc: H, r: H, f: Cada, e: *mut Escolha) -> i32;
    fn GetMonitorInfoW(m: H, i: *mut Info) -> i32;
    fn EnumDisplayDevicesW(d: *const u16, i: u32, a: *mut Aparelho, f: u32) -> i32;
}
#[link(name = "advapi32")] unsafe extern "system" { fn RegGetValueW(k: isize, sub: *const u16, v: *const u16, f: u32, t: *mut u32, d: *mut u32, n: *mut u32) -> i32; }
unsafe extern "system" { fn CreateThread(s: H, pilha: usize, f: unsafe extern "system" fn(H) -> u32, p: H, fl: u32, id: *mut u32) -> H; }

#[repr(C)] struct Escolha { melhor: H, foge: u32, reserva: H, principal: bool }

/// O tamanho guardado no registro para o monitor `\\?\DISPLAY#AOCB502#7&106c&0&UID256#{...}`.
unsafe fn tamanho(id: &[u16]) -> u32 {
    let mut sub = [0u16; 256];
    let mut n = 0;
    let mut por = |c: u16| { if n < 255 { sub[n] = c; n += 1; } };
    for c in b"SYSTEM\\CurrentControlSet\\Enum\\" { por(*c as u16); }
    let mut partes = 0;
    for c in id.iter().skip(4).take_while(|c| **c != 0) {
        if *c == b'#' as u16 { partes += 1; if partes == 3 { break; } por(b'\\' as u16); } else { por(*c); }
    }
    for c in b"\\Device Parameters" { por(*c as u16); }
    const EDID: [u16; 5] = [b'E' as u16, b'D' as u16, b'I' as u16, b'D' as u16, 0];
    let (mut e, mut t) = ([0u8; 1024], 1024);
    if unsafe { RegGetValueW(0x80000002u32 as i32 as isize, sub.as_ptr(), EDID.as_ptr(), 8, null_mut(), e.as_mut_ptr().cast(), &mut t) } != 0 { return 0; }
    edid::diagonal2(&e[..t as usize])
}

unsafe extern "system" fn cada(m: H, _: H, _: H, e: *mut Escolha) -> i32 {
    unsafe {
        let e = &mut *e;
        let mut i = Info { tam: 104, ..zeroed() };
        if GetMonitorInfoW(m, &mut i) == 0 { return 1; }
        let (mut k, mut achou) = (0, false);
        // telas duplicadas: a mesma imagem sai em mais de um monitor
        loop {
            let mut a = Aparelho { tam: 840, ..zeroed() };
            if EnumDisplayDevicesW(i.nome.as_ptr(), k, &mut a, 1) == 0 { break; }
            k += 1;
            if a.estado & 1 == 0 { continue; }
            let d = tamanho(&a.id);
            achou |= d != 0;
            if let Some(f) = edid::serve(d) { if e.melhor.is_null() || f < e.foge { (e.melhor, e.foge) = (m, f); } }
        }
        // monitor que não diz o tamanho só vale se não houver um de 27"; o principal tem preferência
        let principal = i.principal & 1 != 0;
        if !achou && (e.reserva.is_null() || principal && !e.principal) { (e.reserva, e.principal) = (m, principal); }
    }
    1
}

/// O monitor da fita, ou nulo se ele não está em uso.
pub unsafe fn escolher() -> H {
    let mut e = Escolha { melhor: null_mut(), foge: 0, reserva: null_mut(), principal: false };
    unsafe { EnumDisplayMonitors(null_mut(), null_mut(), cada, &mut e); }
    let h = if e.melhor.is_null() { e.reserva } else { e.melhor };
    ALVO.store(h, SeqCst);
    VEZ.fetch_add(1, SeqCst);
    unsafe { SetEvent(ACORDA.load(SeqCst)); }
    h
}
/// A fita está acesa por causa da tela? null = não há monitor.
pub fn em_uso() -> bool { !ALVO.load(SeqCst).is_null() && LIGADO.load(SeqCst) }

pub unsafe fn abrir() {
    unsafe {
        ACORDA.store(CreateEventW(null(), 0, 0, null()), SeqCst);
        CreateThread(null_mut(), 0, viver, null_mut(), 0, null_mut());
    }
}
/// Só pergunta ao monitor enquanto a fita segue a tela.
pub fn vigiar(sim: bool) { if VIGIAR.swap(sim, SeqCst) != sim { unsafe { SetEvent(ACORDA.load(SeqCst)); } } }

struct Cabo {
    contar: unsafe extern "system" fn(H, *mut u32) -> i32,
    pegar: unsafe extern "system" fn(H, u32, *mut Fisico) -> i32,
    ler: unsafe extern "system" fn(H, u8, *mut u32, *mut u32, *mut u32) -> i32,
    soltar: unsafe extern "system" fn(u32, *mut Fisico) -> i32,
}
impl Cabo {
    unsafe fn abrir() -> Option<Self> {
        const DLL: [u16; 10] = { let s = b"dxva2.dll\0"; let mut w = [0; 10]; let mut k = 0; while k < 10 { w[k] = s[k] as u16; k += 1; } w };
        unsafe {
            let m = LoadLibraryW(DLL.as_ptr(), null_mut(), 0x800);
            if m.is_null() { return None; }
            let f = |n: &core::ffi::CStr| { let p = GetProcAddress(m, n.as_ptr().cast()); (!p.is_null()).then_some(p) };
            Some(Self {
                contar: transmute::<H, _>(f(c"GetNumberOfPhysicalMonitorsFromHMONITOR")?), pegar: transmute::<H, _>(f(c"GetPhysicalMonitorsFromHMONITOR")?),
                ler: transmute::<H, _>(f(c"GetVCPFeatureAndVCPFeatureReply")?), soltar: transmute::<H, _>(f(c"DestroyPhysicalMonitors")?),
            })
        }
    }
}

const MAX: usize = 4;
unsafe extern "system" fn viver(_: H) -> u32 {
    unsafe {
        let mut cabo: Option<Cabo> = None;
        let mut fis: [Fisico; MAX] = zeroed();
        let (mut n, mut vez, mut energia, mut desistiu) = (0u32, 0, Energia::default(), false);
        loop {
            WaitForSingleObject(ACORDA.load(SeqCst), if VIGIAR.load(SeqCst) && !desistiu { 3000 } else { SEMPRE });
            let v = VEZ.load(SeqCst);
            if v != vez {
                if let (Some(c), true) = (&cabo, n > 0) { (c.soltar)(n, fis.as_mut_ptr()); }
                (n, vez, energia, desistiu) = (0, v, Energia::default(), false);
            }
            if !VIGIAR.load(SeqCst) || desistiu { continue; }
            if cabo.is_none() { cabo = Cabo::abrir(); }
            let Some(c) = &cabo else { desistiu = true; continue };
            if n == 0 {
                let h = ALVO.load(SeqCst);
                let mut q = 0;
                if (c.contar)(h, &mut q) != 0 && q > 0 && q as usize <= MAX && (c.pegar)(h, q, fis.as_mut_ptr()) != 0 { n = q; }
            }
            // com telas duplicadas basta uma ligada
            let mut valor = None;
            for f in &fis[..n as usize] {
                let (mut t, mut agora, mut max) = (0, 0, 0);
                if (c.ler)(f.h, 0xD6, &mut t, &mut agora, &mut max) != 0 { let a = agora & 0xFF; if valor.is_none() || a == 1 { valor = Some(a); } }
            }
            let ligado = match energia.leitura(valor) {
                Estado::Ligado => true,
                Estado::Desligado => false,
                Estado::SemSuporte => { desistiu = true; true }
                Estado::NaoSei => continue,
            };
            // a escolha mudou no meio da leitura: esta resposta é de outro monitor
            if VEZ.load(SeqCst) == vez && LIGADO.swap(ligado, SeqCst) != ligado { SetEvent(AVISO.load(SeqCst)); }
        }
    }
}
