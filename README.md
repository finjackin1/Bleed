# Bleed

A cor da tela vaza para a parede: a fita de LED atrás do monitor acompanha a imagem. Para Windows, leve e sem instalar nada.

## Só serve para esta fita

**Robobloq USB para monitor de 27"** (`1A86:FE07`), com **65 LEDs**: 17 na direita, 31 em cima e 17 na esquerda, começando embaixo à direita. Em outro tamanho ou modelo, as cores saem no lugar errado ou a fita nem acende.

## O que ele faz

- Segue as cores da borda da tela, a até 60 quadros por segundo.
- Acha sozinho o monitor de 27", pelo tamanho que ele informa ao Windows, mesmo que não seja o principal.
- Apaga a fita quando esse monitor sai de uso ou é desligado, e acende quando ele volta. Desligado no botão, depende de o monitor responder pelo cabo (DDC/CI).
- **Modos:** Filme (suave), Jogo (rápido) e Vivo (cor forte).
- **Cena escura:** apaga a fita ou deixa uma luz fraquinha.
- **Cor da parede:** compensa a parede que não é branca.
- Ignora as tarjas pretas de filme.
- Apaga a fita junto com a tela e com o Windows.

Tudo fica no ícone perto do relógio. As escolhas são salvas em `HKCU\Software\Bleed`.

## Como compilar

Precisa do [Rust](https://rustup.rs) com o MSVC.

```
cargo build --release
```

O programa sai em `target\release\Bleed.exe`. Para abrir com o Windows, ponha um atalho dele na pasta que abre com `shell:startup`.

## Iluminação Dinâmica (opcional)

Experimental, para o Windows 11 22H2 ou mais novo. O driver virtual `FHubLuz` faz a fita aparecer em Configurações > Personalização > Iluminação Dinâmica:

- **Chave da fita ligada:** valem as cores do Windows, e o ícone some.
- **Chave desligada:** a fita segue a tela, e o ícone volta.

Sem o driver, a fita segue a tela sempre.

1. Compile com `ferramentas\compilar-driver.ps1`. Precisa do MSVC e do WDK.
2. Como administrador, rode `dist\driver\driver-instalar.ps1`.

O instalador põe um certificado local na lista de confiança do Windows e apaga a chave privada depois de assinar. Para desfazer tudo, rode `driver-remover.ps1` como administrador.

## Licença

GPLv3, veja [LICENSE](LICENSE). Componentes de terceiros em [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

O Bleed não tem ligação com a Robobloq nem com a Microsoft.
