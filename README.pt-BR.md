# iPaste

> Gerenciador de área de transferência gratuito e de código aberto para Windows e macOS, com histórico local, compartilhamento na rede local, colagem de arquivos, OCR offline e autenticador integrado.

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **Português (Brasil)** · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![GitHub Releases](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Plataforma](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#plataformas-compatíveis)
[![Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![Licença](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

O iPaste registra automaticamente o que você copia. Abra o painel principal, selecione um item e pressione Enter para colá-lo no app que você estava usando.

## Capturas de tela

![Seis itens da área de transferência em duas colunas, incluindo um link fixado, uma imagem, uma amostra de cor e um PDF](docs/assets/screenshots/pt-BR/clipboard.webp)

<details>
<summary>Compartilhar na rede local</summary>

![Janela de compartilhamento na rede local com QR code, link e tempo restante](docs/assets/screenshots/pt-BR/lan-share.webp)

</details>

<details>
<summary>Autenticador</summary>

![Seis contas no autenticador, cada uma com um código de seis dígitos e um indicador circular do tempo restante](docs/assets/screenshots/pt-BR/authenticator.webp)

</details>

[Experimentar os painéis no site do iPaste](https://ipaste.app/pt-BR/#features)

## Recursos

O iPaste reconhece textos, links, cores, HTML, imagens e arquivos.

- **Histórico local da área de transferência** — O conteúdo copiado é salvo automaticamente, sem duplicatas. Escolha por quantos dias manter o histórico ou pause o registro quando precisar.
- **Fixe o que você usa sempre** — Clique com o botão direito em um item e escolha Fixar. Ele fica acima dos itens novos e não é removido ao limpar o histórico.
- **Organize o conteúdo salvo** — Separe comandos e respostas frequentes em categorias por cor. Os trechos salvos continuam disponíveis depois de limpar o histórico.
- **Referências a arquivos** — O iPaste guarda a localização de um arquivo por vez, não seu conteúdo. Enquanto o original estiver acessível, você pode colar o arquivo ou seu caminho.
- **Cópia cumulativa** — Quando esta opção está ativa, os textos copiados no intervalo definido são reunidos em um só item.
- **Compartilhe na rede local** — Clique com o botão direito em um texto, imagem ou arquivo para compartilhá-lo. Quem estiver na mesma rede pode ler o código QR ou abrir o link sem instalar o iPaste. O link vale por cinco minutos, mesmo se você fechar a janela. Use Encerrar compartilhamento para interromper antes.
- **Autenticador** — Adicione contas com uma chave secreta ou um código QR e gere códigos de seis dígitos offline. Selecione uma conta e pressione Enter ou dê um clique duplo para colar o código.
- **OCR de imagens (macOS / Windows)** — Amplie ou gire imagens no visualizador. Depois de reconhecer o texto, selecione e copie as palavras diretamente na imagem.

## Download

[Baixar o iPaste](https://github.com/iPaste-app/iPaste/releases/latest)

O atualizador verifica a assinatura de cada versão antes de instalá-la.

## Plataformas compatíveis

| Plataforma | Arquitetura | Status |
| --- | --- | --- |
| Windows | x64 | Compatível |
| macOS | Apple Silicon, Intel | Compatível |
| Linux | x86_64 | X11 e Wayland · `.deb` / AppImage |

No X11, o atalho global abre o painel e Enter cola o item no aplicativo anterior. No Wayland, abra o iPaste pela bandeja ou pelo menu de aplicativos, selecione um item e cole-o no aplicativo de destino. A captura em segundo plano depende do compositor. O OCR de imagens está disponível no macOS e no Windows.

No Windows, instale o WebView2 Runtime se ainda não estiver instalado. No macOS, conceda a permissão de Acessibilidade para colar em outros apps.

## Primeiros passos

1. Com o iPaste em segundo plano, copie como de costume. Para abrir o app ao entrar no sistema, ative a opção Iniciar ao entrar nas configurações.
2. Abra o painel com <kbd>⌘⇧V</kbd> / <kbd>Ctrl+Shift+V</kbd>. No Wayland, abra o iPaste pelo menu de aplicativos ou pela bandeja. Use <kbd>⌘F</kbd> / <kbd>Ctrl+F</kbd> para buscar.
3. Selecione um item e pressione Enter ou dê um clique duplo. No Wayland, cole-o no aplicativo de destino.

Nas configurações, abra **Geral → Idioma** para escolher um dos 17 idiomas da interface.

## Privacidade e dados

O histórico e as categorias salvas ficam em um banco de dados SQLite no seu dispositivo. O histórico registrado automaticamente não é enviado, nem mesmo com a sincronização de categorias ativada.

Para sincronizar textos, links, cores e HTML das categorias salvas, informe o endereço da API e a chave do seu servidor nas configurações. Imagens e referências a arquivos ficam no dispositivo.

As contas ficam no banco de dados SQLite local e não são sincronizadas. Os códigos TOTP são gerados offline e não entram no histórico do iPaste ao serem copiados ou colados pelo autenticador.

## Tecnologias

O iPaste usa Tauri 2 e Rust para integrar a bandeja do sistema, os atalhos globais e a área de transferência. O rusqlite faz a persistência em SQLite. A interface usa Vue 3, TypeScript, Pinia, Vite e Tailwind CSS 4.

## Desenvolvimento

### Requisitos

Instale Node.js 22 ou superior, npm 10 ou superior e a versão estável do Rust. No macOS, instale as Xcode Command Line Tools. No Windows, instale o Microsoft C++ Build Tools e o WebView2 Runtime.

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### Instalar dependências

```bash
npm install
```

### Prévia no navegador

```bash
npm run dev
```

A prévia no navegador usa dados de exemplo. Execute o aplicativo desktop para acessar a área de transferência do sistema.

### Desenvolvimento do aplicativo desktop

```bash
npm run tauri dev
```

### Compilação

```bash
npm run build
npm run tauri build
```

## Estrutura do projeto

- `src/` — Interface Vue e estado da aplicação
- `src-tauri/` — Configuração do Tauri e código nativo em Rust
- `scripts/` — Ferramentas de versão e distribuição
- `docs/` — Documentação e capturas de tela
- `key/` — Chave pública das atualizações
- `.github/workflows/` — Compilação e assinatura das versões desktop

## Como funciona

O código em Rust monitora a área de transferência, identifica textos duplicados pelo hash do conteúdo e grava as entradas em SQLite. O painel Vue recebe as alterações. As imagens ficam no diretório de dados do aplicativo.

Ao colar um trecho, o iPaste o grava na área de transferência e aciona o atalho de colar no aplicativo que estava em uso.

O macOS usa o framework Vision. No Windows, baixe o modelo PP-OCRv6 Tiny ou Small nas configurações. O ONNX Runtime executa o reconhecimento offline.

## Como contribuir

Relatos de problemas e pull requests são bem-vindos. Para mudanças maiores, abra uma issue antes da implementação. Antes de enviar um pull request, execute os comandos abaixo.

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

## Licença

O iPaste é distribuído sob a licença Apache 2.0. Ao redistribuí-lo, mantenha a [licença](LICENSE), os avisos de direitos autorais e o arquivo [NOTICE](NOTICE). Identifique os arquivos modificados.
