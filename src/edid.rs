//! Contas do monitor: o tamanho físico que ele informa (EDID) e a leitura de ligado/desligado (DDC/CI, código D6).

/// Diagonal ao quadrado, em mm². 0 = não informa (projetor, TV antiga, monitor virtual).
pub fn diagonal2(e: &[u8]) -> u32 {
    if e.len() < 128 { return 0; }
    // o primeiro modo detalhado traz milímetros; o cabeçalho, só centímetros
    let (l, a) = (e[66] as u32 | (e[68] as u32 >> 4) << 8, e[67] as u32 | (e[68] as u32 & 15) << 8);
    let (lc, ac) = (e[21] as u32 * 10, e[22] as u32 * 10);
    let confere = |mm: u32, cm: u32| cm == 0 || mm.abs_diff(cm) <= 20; // alguns põem a proporção (16×9) no lugar do tamanho
    if (e[54] | e[55]) != 0 && l > 0 && a > 0 && confere(l, lc) && confere(a, ac) { l * l + a * a } else if lc > 0 && ac > 0 { lc * lc + ac * ac } else { 0 }
}

/// Quanto a diagonal foge das 27" da fita, ou None se passa de 1,5" para mais ou para menos.
pub fn serve(d2: u32) -> Option<u32> { (419_904..=524_176).contains(&d2).then(|| d2.abs_diff(470_322)) }

/// Junta as leituras de energia do monitor.
#[derive(Default)]
pub struct Energia { respondeu: bool, falhas: u8 }
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Estado { Ligado, Desligado, NaoSei, SemSuporte }
impl Energia {
    /// 1 = ligado, 2 a 5 = em espera ou desligado, None = não respondeu.
    /// Quem respondia e se calou 3 vezes desligou; quem nunca respondeu não tem o recurso.
    pub fn leitura(&mut self, v: Option<u32>) -> Estado {
        match v {
            Some(v) => { self.respondeu = true; self.falhas = 0; if (2..=5).contains(&v) { Estado::Desligado } else { Estado::Ligado } }
            None => {
                self.falhas = self.falhas.saturating_add(1);
                if self.falhas < 3 { Estado::NaoSei } else if self.respondeu { Estado::Desligado } else { Estado::SemSuporte }
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn edid(cm: (u8, u8), mm: (u32, u32)) -> [u8; 128] {
        let mut e = [0; 128];
        (e[21], e[22], e[54], e[66], e[67], e[68]) = (cm.0, cm.1, 1, mm.0 as u8, mm.1 as u8, ((mm.0 >> 8) << 4 | mm.1 >> 8) as u8);
        e
    }
    #[test]
    fn acha_o_de_27() {
        let (aoc, arzopa) = (diagonal2(&edid((60, 34), (598, 336))), diagonal2(&edid((31, 17), (309, 174))));
        assert_eq!((aoc, arzopa), (598 * 598 + 336 * 336, 309 * 309 + 174 * 174));
        assert!(serve(aoc).is_some() && serve(arzopa).is_none());
        for (l, a, sim) in [(531, 299, false), (597, 336, true), (609, 349, true), (698, 393, false), (708, 399, false)] { assert_eq!(serve(l * l + a * a).is_some(), sim, "{l}x{a}"); } // 24, 27, 27,6, 31,5 e 32"
    }
    #[test]
    fn edid_estranho() {
        assert_eq!(diagonal2(&edid((60, 34), (160, 90))), 600 * 600 + 340 * 340); // proporção no lugar do tamanho
        assert_eq!(diagonal2(&edid((0, 0), (0, 0))), 0);
        assert_eq!(diagonal2(&[]), 0);
    }
    #[test]
    fn energia() {
        use Estado::*;
        let mut e = Energia::default();
        assert_eq!([None, None, None].map(|v| e.leitura(v)), [NaoSei, NaoSei, SemSuporte]);
        let mut e = Energia::default();
        assert_eq!([Some(1), None, None, Some(1), None, None, None, Some(4), Some(5), Some(1)].map(|v| e.leitura(v)), [Ligado, NaoSei, NaoSei, Ligado, NaoSei, NaoSei, Desligado, Desligado, Desligado, Ligado]);
    }
}
