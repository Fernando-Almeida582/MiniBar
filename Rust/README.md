# MiniBar 2.0.12 — Rust

Player compacto nativo para Windows, de Fernando Almeida. Esta edição substitui a implementação .NET/WPF por Rust e APIs do Windows. Não carrega CLR, WPF, Electron ou WebView. O áudio continua sendo reproduzido pelo aplicativo de origem.

## Usar

Extraia o pacote e execute MiniBar.exe. Encerre a versão anterior na bandeja antes: as duas edições compartilham a trava de instância única. Clique com o botão direito para configurar posição, exibição, temas e inicialização com o Windows. O executável não requer instalação do Rust ou do .NET. Destino: Windows x64 com APIs de mídia do Windows 10/11; os testes locais foram realizados no Windows 11.

Preferências anteriores são lidas de `%LOCALAPPDATA%\MeuPlayer\preferencias.json`. A pasta antiga é mantida para compatibilidade. Ao habilitar a inicialização automática, o registro de usuário aponta para o caminho atual do executável: mantenha-o em uma pasta definitiva.

## Funcionalidades portadas

- Sessões de mídia do Windows: capa, título, artista, anterior, reproduzir/pausar e próxima, respeitando as capacidades informadas pela origem.
- Clique na mídia para abrir a origem. Em navegadores, busca de aba por UI Automation, com tentativa de identificar uma aba audível do YouTube durante anúncios. O resultado depende dos dados de acessibilidade expostos pelo navegador.
- Minutagem em popup ao passar o mouse, com clique ou arraste para buscar. O comando valida a faixa e a origem para evitar buscar em outra música após uma troca.
- Letras sincronizadas no lugar do título, quando habilitadas e disponíveis. Prioridade para arquivos LRC locais da pasta legada; consulta opcional ao LRCLIB. Sem letra, mantém o título. Largura aumenta conforme o espaço disponível e não diminui a cada verso.
- Bateria de dispositivos Bluetooth compatíveis e HID USB com relatórios padrão de bateria. Inclui receptores 2,4 GHz somente quando expõem esses relatórios; protocolos proprietários não são implementados. Consulta inicial imediata e atualização a cada 15 segundos, quando a opção está habilitada.
- Treze temas, incluindo o adaptativo calculado a partir da capa. Ícones incorporados ao executável e indicação de ausência de dispositivos.
- Posição fixa à esquerda ou direita, busca de espaço livre na barra, alternativa acima dela, múltiplos monitores, modo solto horizontal/vertical e opções de ficar atrás das janelas.
- Ocultação configurável em tela cheia por monitor, recuperação de posição sem ativar a janela e popups colocados à frente do player.

A interface é desenhada em GDI; transparência e métricas podem diferir da edição WPF. Esta edição é um widget independente, sem modificar ou injetar código no Explorer. Não inclui a edição Windhawk descartada, visualização de áudio ou captura de microfone.

## Arquitetura

`main.rs` mantém a instância única e coordena encerramento. `ui.rs` executa o loop de mensagens Win32 em uma única thread; `paint.rs` desenha com buffer e libera objetos GDI. A atualização visual usa revisões do estado compartilhado para evitar redesenhos ociosos. Uma janela por monitor compartilha as mesmas consultas de mídia, bateria e letras.

`media.rs` usa GSMTC/WinRT em uma thread MTA, com atualização de aproximadamente 750 ms e canal limitado para comandos. A posição é interpolada por tempo monotônico. Capas são limitadas antes da decodificação e reduzidas por WIC para BGRA de 96 pixels.

`source.rs` identifica processos e janelas e percorre uma árvore de acessibilidade com limites de tempo e quantidade de elementos. `native.rs` trata monitores, DPI, barra, ordem das janelas, detecção de tela cheia, bandeja e registro de inicialização. A busca de espaço na barra ocorre fora da thread da interface.

`battery.rs` lê propriedades de dispositivos do Windows e relatórios HID Feature padrão. `extras.rs` separa os trabalhos de bateria e letras. Letras usam cache limitado, inclusive de resultados ausentes, e WinHTTP com HTTPS, limites de tamanho e tempo. `lyrics.rs` analisa LRC com limites de entrada e busca binária. `config.rs` preserva os nomes PascalCase do JSON anterior e grava por substituição de arquivo temporário.

A consulta ao LRCLIB transmite título, artista, álbum e duração para localizar a letra; ela só ocorre com a opção de letras habilitada. Não há telemetria ou download automático de executáveis. Rust reduz classes de falhas de memória no código seguro, mas as chamadas FFI Win32 usam blocos unsafe e continuam exigindo revisão.

## Compilar

Ferramentas: Rust/Cargo estável, Windows x64 e compilador/linker nativo com compilador de recursos. Para o alvo MSVC, instale as ferramentas C++ do Visual Studio e o Windows SDK. Execute na pasta do projeto:

```powershell
cargo build --release --locked
cargo test --locked
cargo clippy --all-targets --locked
```

Saída: `target/release/MiniBar.exe`. `build.rs` incorpora ícones, manifesto DPI e informações de versão com embed-resource. O Cargo.lock fixa as dependências; o perfil release usa LTO, otimização de tamanho e remoção de símbolos.

A distribuição fornecida foi compilada com Rust 1.100.0, alvo x86_64-pc-windows-gnu e LLVM-MinGW 20261117 (MSVCRT), com ligação estática do runtime de suporte. O alvo MSVC é uma alternativa de compilação, ainda não validada nesta entrega. Dependências principais: windows 0.62.2, windows-future/windows-collections 0.3.2, serde 1, serde_json 1, sha2 0.10.9 e embed-resource 3.0.12. Consulte Cargo.lock para as versões exatas de todas as dependências.

## Validação e limites

Trinta testes automatizados cobrem configuração legada, limites e análise de letras, temas, cálculos de espaço, detecção geométrica de tela cheia, identificação de fontes e recursos nativos. O teste Win32 também verifica a ordem de popup, restauração de uma janela minimizada e preservação do foco usando janelas fora da área visível.

Foi realizado teste de inicialização do aplicativo em dois monitores, com leitura de bateria e popup nativo. Essa verificação não substitui testes de uso prolongado: reprodução real, busca de minutagem, abas com anúncios e jogos em tela cheia ainda precisam ser verificados no uso diário. O aplicativo e o código estão disponíveis para revisão; esta entrega não é uma declaração de paridade integral já validada com a versão .NET.

## Ajustes da versão 2.0.1

A área da capa e dos textos ganha destaque ao passar o mouse. A faixa de minutagem tem marcador visível, tempo atual à esquerda e duração à direita; permite clicar ou arrastar. O popup permanece aberto na passagem do mouse entre a mídia e a faixa, e o clique na mídia continua abrindo o aplicativo de origem.

Título e artista usam fontes maiores (12 e 11 pixels lógicos), com ClearType e escala por DPI. O popup aparece já no movimento do mouse, sem aguardar o próximo ciclo periódico. Sua largura respeita a tela e o modo solto horizontal também limita a largura do texto ao espaço disponível.

A prévia de minutagem no teste isolado --smoke-test usa uma duração e posição sintéticas; não é uma validação da busca em um aplicativo real.

## Títulos e altura — 2.0.2

A largura do título é medida com a mesma fonte usada no desenho e pode crescer de 143 até 480 pixels lógicos, respeitando o espaço livre. Títulos maiores que a área disponível rolam ao passar o mouse, com pausas nas extremidades. O temporizador de animação é ativado somente para esse caso e encerrado após sair da área.

A altura das linhas usa a medida real da fonte por DPI, com margem para acentos e letras descendentes. Título, artista, capa e controles têm espaço e alinhamento recalculados; a correção também vale para o modo vertical. A barra de minutagem e o clique que abre a origem continuam disponíveis.

## Tema Adaptável ao Windows — 2.0.3

Menu de contexto > Tema > Adaptável ao Windows. Segue a preferência de claro/escuro da barra de tarefas (SystemUsesLightTheme), independentemente do modo dos aplicativos. Quando a opção de mostrar destaque na barra está habilitada no modo escuro, utiliza a cor configurada para a superfície do menu Iniciar/barra. Texto, borda e hover recebem contraste conforme o fundo.

As preferências de personalização são somente lidas. Há cache de cores, atualização em notificações do Windows e verificação de mudanças a cada dois segundos somente quando o tema está selecionado. Nenhum processo é injetado, nenhuma captura de tela é usada e as configurações do Windows não são modificadas.

A cor aproxima a superfície da barra; efeitos de translucidez, papel de parede e personalizações de terceiros podem produzir diferenças. Este tema é separado do Adaptativo, que continua usando a capa da mídia. Agora são doze temas.

## Transparência real e bateria

Menu > Tema > Totalmente transparente (sem bordas). O fundo tem alfa zero, sem preenchimento ou contorno externo. Texto, controles e capa permanecem opacos; o hover mantém seu destaque temporário. Os popups de minutagem continuam com fundo para leitura.

O compositor usa UpdateLayeredWindow com BGRA pré-multiplicado. A cobertura dos textos GDI é reconstruída com duas passagens neutras; neste tema a suavização é em escala de cinza para evitar franjas de ClearType em fundo transparente. A troca para os temas tradicionais restaura a composição anterior e o ClearType. Os buffers são limitados ao tamanho do widget, com liberação de bitmaps e DCs após o desenho.

Áreas com alfa zero deixam os cliques passarem para a janela abaixo, conforme o comportamento da janela layered. Use capa, texto, controles ou ícone da bandeja para interagir/abrir o menu. O modo totalmente transparente usa texto claro, indicado para fundos escuros.

A porcentagem da bateria passou de 9 para 11 pixels lógicos, em seminegrito e com a cor principal do texto. Ícone e porcentagem ficam centralizados em uma coluna maior, com espaço vertical para não cortar o número. Esse ajuste vale para todos os temas.

## Hover no tema transparente — 2.0.5

A região da mídia é tratada como uma área contínua, incluindo o espaço entre capa e textos. Enquanto o tema totalmente transparente está ativo, a posição do ponteiro é verificada a cada 50 ms, sem hooks globais ou eventos sintéticos de mouse. O destaque é enviado ao compositor quando o alvo muda, tornando clicável a área realçada. O restante do fundo continua com alfa zero.

A ordem nativa das janelas é consultada para não reagir através de outra janela que esteja cobrindo o player. O temporizador extra é encerrado ao mudar de tema. As verificações nativas cobrem uma área vazia alcançável e a mesma área coberta por outra janela.

## Proporções e capa — 2.0.6

A referência de medidas passou a ser o layout real da .NET 1.5.3: capa 27x27, controles 26x28, título Segoe UI 11 seminegrito, artista Segoe UI 10 e bateria 10 normal. No cenário horizontal com uma bateria e área de texto de 143, a medida de referência é 314x35 pixels lógicos. Margens, posição da capa e divisão das linhas foram alinhadas a esse layout. A expansão de texto quando há espaço, a rolagem ao passar o mouse e o tema totalmente transparente continuam disponíveis.

A capa deixa de usar StretchDIBits com redução simples: recebe filtro de área no tamanho final, recorte central preservando proporção e composição de alfa pré-multiplicado. Isso evita descartar detalhes finos, distorcer miniaturas retangulares e criar halos em imagens com transparência. Os testes incluem detalhes alternados, recorte e alfa. O comportamento de pressionar/soltar também redesenha o feedback imediatamente.

A referência da capa usada no teste de renderização foi uma miniatura PNG real da sessão do Spotify em outra faixa; não se afirma que o teste reproduziu especificamente a capa de Basement Dwellers. A geometria foi comparada à medição do WPF e a renderização foi inspecionada em 100% e 125%.

## Portes das edições .NET 1.5.4 e 1.5.5 — Rust 2.0.7

Exibir > Uniformizar tamanho nos monitores. Habilitada por padrão, compartilha a chave UniformMonitorSize com a .NET. A opção usa como referência a maior escala de DPI observada e respeita a altura disponível na barra. Desativada, volta à escala individual do Windows. O modo solto mantém o comportamento anterior. A lógica de espaço livre, fonte, capa, hover e popup usa o mesmo fator visual.

O inventário de bateria é resumido em GUIDs de 16 bytes e porcentagens, liberando a coleção WinRT de dispositivos antes de consultar os demais grupos. Leituras idênticas não provocam redesenho. A busca de espaço na barra agora usa propriedades UI Automation em cache, AutomationElementMode_None, sem reter referências completas aos elementos; preserva limites de consulta e só publica resultados completos.

GCConserveMemory e execução x86 eram estratégias específicas da .NET. O equivalente aqui é liberação determinística de recursos e caches limitados; esta edição continua nativa x64, sem CLR. Não foi acrescentado um runtime .NET nem empacotamento de assemblies.

As fontes de texto passaram para DirectWrite: Segoe UI, título 11 seminegrito, artista e porcentagem 10 normal. A medição usa o mesmo motor nativo e foi comparada às métricas FormattedText do WPF. A suavização é em escala de cinza para preservar a transparência sem franjas coloridas. Os buffers de texto retidos têm orçamento de 1 MiB e quantidade limitada. GDI permanece como fallback e para os símbolos Segoe MDL2 Assets.

--memory-profile executa um diagnóstico explícito de 30 segundos com janelas fora da tela e configuração de teste, sem gravar preferências ou controlar a reprodução. MINIBAR_PROFILE_OUTPUT seleciona o arquivo JSON, contendo working set total, privado, memória comprometida e CPU. Não usa limpeza artificial do working set. A execução normal não ativa esse modo.

Foram aprovados 30 testes, incluindo DPI 100%/125%, limite da barra, preferência compartilhada, métricas de fonte do WPF, reticências DirectWrite e composição transparente. O teste de uso desta entrega encontrou um monitor conectado; os cenários de DPI misto foram validados por testes do cálculo, não por uma nova inspeção física de duas telas simultâneas.

Os textos de minutagem usam Segoe UI 11; avisos de ausência de dispositivos usam 9 e dicas usam 12, conforme as medidas correspondentes da edição WPF. A rolagem de títulos é recortada à área da mídia; um teste nativo verifica que as letras não invadem os controles vizinhos.
## Abrir a origem da mídia — 2.0.8

O clique na mídia traz a janela de origem à frente e a maximiza, inclusive quando estava minimizada. Não envia F11 nem força tela cheia no vídeo. A maximização é reaplicada após a seleção da aba para evitar que o provedor restaure a janela em tamanho normal.

A identificação combina título original, artista/álbum, indicação de áudio e propriedades acessíveis das abas. Inclui YouTube, HBO Max/Max, Netflix, Disney+, Prime Video, Apple TV+, Paramount+, Globoplay, Crunchyroll, Twitch, Vimeo, Plex (domínio), Spotify, Deezer e SoundCloud. Outros sites usam a correspondência genérica de título ou áudio. O objetivo é selecionar a aba existente, sem abrir uma página inicial genérica. Empates de baixa confiança não selecionam uma aba arbitrária.

A consulta permanece limitada a 700 elementos e aproximadamente 2,2 segundos, fora da thread de interface. Não exige extensão, cookies ou credenciais. O funcionamento depende dos metadados da sessão do Windows e da acessibilidade oferecida pelo navegador; não há garantia de identificar todos os serviços ou páginas.

Validação desta edição: 35 testes aprovados e compilação release x64. Uma aba real do HBO Max foi encontrada pela leitura de acessibilidade do Brave. Não havia sessão de mídia ativa durante a tentativa de teste completo de abertura; portanto, o clique com reprodução ativa e a maximização ainda precisam ser conferidos em uso real.
