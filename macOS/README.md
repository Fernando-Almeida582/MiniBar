# MiniBar para macOS — prévia 0.1.3

Widget nativo SwiftUI/AppKit, com um pacote universal `arm64` (chips M) + `x86_64` (Intel), para **macOS 14 Sonoma ou superior**. A implementação busca os recursos da edição Windows; as integrações e o comportamento ainda precisam de validação real. **Esta prévia não deve ser tratada como uma versão estável com paridade total.**

## Instalar e abrir

Extraia `MiniBar-macOS-universal.zip`, mova **MiniBar.app** para Aplicativos e abra. A assinatura local é ad hoc, sem certificado Developer ID nem notarização. Se o sistema bloquear, use **Privacidade e Segurança → Abrir Mesmo Assim**, sem desativar o Gatekeeper.

O ícone de onda fica na barra de menus e oferece reprodução, preferências e saída. O menu de contexto do widget também abre as preferências. Autorize Music e Spotify em **Privacidade e Segurança → Automação** quando solicitado. O MiniBar não abre esses aplicativos automaticamente durante a consulta.

## Recursos e equivalência com Windows

| Recurso | Implementação macOS e limite |
| --- | --- |
| Faixa, artista, álbum, capa | Music e Spotify por Apple Events; navegadores pela extensão opcional. Capa depende do que a origem fornece. |
| Anterior, reproduzir/pausar, próxima | Comandos nativos no Music e Spotify. Extensão usa os handlers Media Session da página; há fallback para botões do YouTube/Spotify Web. Sites sem esses handlers/botões não oferecem anterior/próxima. |
| Progresso e seleção de minutagem | Slider com posição/duração. Seek depende de mídia finita e do suporte da origem; transmissões ao vivo podem não permitir. |
| Abrir a origem | Ativa Music/Spotify ou a aba correspondente no navegador conectado. |
| Letras sincronizadas no título | LRC local prioritário, múltiplas marcas e offset. Consulta LRCLIB opcional, desligada por padrão. Sem letra válida, mantém o título. |
| 11 temas | Mesmas opções nominais e paleta de origem. Adaptativo calcula a cor a partir da capa; aparência nativa difere do WPF. |
| Fixo à esquerda/direita | Janela posicionada nos cantos inferiores da área útil do monitor, respeitando o espaço reservado ao Dock. Não é uma integração dentro do Dock. |
| Flutuante horizontal/vertical | Arraste pelo fundo; posição salva por índice de monitor. |
| Múltiplos monitores | Uma janela por monitor; estado e consultas compartilhados. |
| Ocultar em tela cheia | Estimativa pelas dimensões das janelas, no modo fixo; precisa de validação em jogos/Spaces/monitores distintos. |
| Ficar atrás das janelas | Nível de janela normal. Outras janelas podem cobrir o widget; recupere pelo menu. |
| Bateria Bluetooth/USB/2,4 GHz | Combina acessórios de energia do macOS (`pmset -g accps`, incluindo fones de áudio), Bluetooth conectado, propriedades I/O Registry, campos Feature HID padrão e fontes UPS/USB, a cada 30 s em uma fila separada da reprodução. Quando conectado sem porcentagem, exibe bateria indisponível. Protocolos proprietários não expostos continuam dependentes de integração do fabricante. |
| Iniciar com o sistema | ServiceManagement, habilitado explicitamente pelo usuário. Requer autorização do macOS; coloque o app na pasta definitiva primeiro. |

No layout horizontal, a largura cresce conforme o título/verso e mantém a maior largura durante a faixa, limitada à área útil do monitor e a 1.100 pontos. O alinhamento e a distribuição de espaço diferem da barra de tarefas do Windows. Letras e preferências do Windows não são importadas automaticamente.

## Extensão opcional para navegadores

### Sem extensão

1. No MiniBar, abra **Preferências → Navegadores** e ligue **Controlar mídia sem extensão**.
2. No Safari, mostre os recursos para desenvolvedores e habilite **Permitir JavaScript de Eventos Apple**. No Chrome, procure a opção em **Visualizar → Desenvolvedor**. Em outros navegadores, a opção depende da versão e do menu disponível.
3. Inicie um vídeo ou áudio e autorize o MiniBar quando o macOS pedir. Em **Origem**, escolha **Automática** ou **Navegador**.

A integração consulta somente navegadores abertos. Há adaptadores para Safari, Safari Technology Preview, Chrome, Brave, Edge, Chromium, Arc, Vivaldi, Opera e Opera GX. A disponibilidade depende do dicionário de automação e da permissão de JavaScript de cada versão. Ela lê áudio e vídeo HTML na página principal, inclusive arquivos locais que o navegador consiga reproduzir, e oferece play, pause e ajuste de posição onde o player permitir. Capas e metadados adicionais dependem do site. Firefox, páginas sem automação e players incorporados em iframes ficam fora dessa opção.

Para arquivos em aplicativos desktop, selecione **QuickTime Player**, **VLC** ou **Automática**. O MiniBar controla o que o aplicativo consegue abrir, como MP4 no QuickTime e MP4 ou MKV no VLC.

### Com extensão

1. Extraia `MiniBar-BrowserExtension.zip` em uma pasta definitiva. Os fontes estão em `macOS/BrowserExtension`.
2. No Chrome, Edge ou Brave, abra a página de extensões, ative o modo de desenvolvedor e escolha **Carregar sem compactação** para essa pasta.
3. Copie o ID da extensão (32 letras). Abra **MiniBar → Preferências → Navegadores**, selecione **Brave**, **Chrome**, **Edge** ou **Chromium**, informe o ID e clique em **Conectar extensão a este aplicativo**. A configuração escreve somente no navegador escolhido; falhas em outro navegador não bloqueiam a instalação.
4. Recarregue a extensão e as abas com mídia. Escolha **Automática** ou **Navegador** como origem.

A extensão solicita acesso a páginas e abas para ler elementos `audio`/`video`, metadados da mídia e identificar/ativar a aba. Não lê histórico, perfis, credenciais ou cookies. Opera somente nas páginas onde o navegador permite scripts; páginas internas, players sem elementos HTML de mídia e algumas proteções de conteúdo não são compatíveis. A integração ainda não foi publicada em loja nem testada ponta a ponta em navegadores reais. Safari e Firefox não estão incluídos nesta prévia.

A conexão instala um launcher e um manifest Native Messaging para o navegador escolhido **somente para a conta atual** em `~/Library/Application Support`. O launcher aponta para a posição atual do `.app`; se mover o aplicativo, conecte novamente. O host troca JSON com o aplicativo pela pasta `MiniBar`, sem servidor de rede local. Cada navegador mantém apenas a sessão de mídia mais recente; disputa entre várias abas e vários navegadores simultâneos ainda precisa de melhoria.

Para remover a integração, apague a extensão no navegador e os arquivos `br.com.fhcalmeida.minibar.json` em `Google/Chrome/NativeMessagingHosts`, `Microsoft Edge/NativeMessagingHosts`, `BraveSoftware/Brave-Browser/NativeMessagingHosts` e `Chromium/NativeMessagingHosts`, dentro de `~/Library/Application Support`.

## Dados e privacidade

Preferências no domínio `br.com.fhcalmeida.minibar`; letras em `~/Library/Application Support/MiniBar/Letras`. A ponte de navegador guarda o último título/artista/posição em `browser.json` nessa pasta até uma nova atualização. Não há telemetria nem captura de áudio/tela.

A busca opcional de letras envia título, artista, álbum e duração ao LRCLIB por HTTPS. Capa remota usa a URL HTTPS fornecida pela origem. **Associar arquivo .lrc** salva uma cópia local para a faixa atual. O nome do arquivo é um hash do título/artista.

## Compilar e testar

Requer Xcode e Command Line Tools; não depende de .NET nem de pacotes de terceiros:

```sh
bash macOS/build.sh
"macOS/dist/MiniBar.app/Contents/MacOS/MiniBar" --self-test
node --test macOS/Tests/browser.test.cjs
```

O script compila as duas arquiteturas e gera os ZIPs em `macOS/dist`. `SIGN_IDENTITY` aceita uma identidade de assinatura no Keychain; a notarização exige uma etapa separada e credenciais do proprietário.

Os testes verificam LRC, os 11 temas, codificação de mensagens e, com objetos simulados, coleta de metadados, controles HTML, handlers Media Session e roteamento de comandos a abas/frames. Não substituem testes reais de Apple Events, capa, LRCLIB, bateria, extensão, login automático ou comportamento das janelas. Ainda faltam validação visual, Mac Intel físico e macOS mínimo.

Referência: [permissão de automação da Apple](https://developer.apple.com/documentation/bundleresources/information-property-list/nsappleeventsusagedescription).


## Mudanças da prévia 0.1.1

- **Widget, Barra de menus ou Ambos**, em Preferências → Aparência e posição → Exibir em. O modo de barra de menus remove o widget da área de trabalho; mostra capa e título opcional, e abre controles, minutagem e bateria no menu.
- **Modo compacto**, ativado por padrão nesta atualização, com layout Horizontal (300 × 96 pontos) ou Vertical (168 × 232 pontos). A largura não cresce com o título nesse modo. Use a seta para abrir/recolher os controles.
- **Alça de arraste** no topo com cursor de mão aberta; arrastar transforma a posição em flutuante e salva as coordenadas. Capa e título continuam clicáveis, com cursor de mão e hover.
- **Barra de progresso** com área de clique maior, tempo atual/duração, prévia estável ao arrastar e apenas um comando ao soltar. Setas esquerda/direita e VoiceOver ajustam em 5 segundos.
- **Bateria de acessórios de áudio**, Bluetooth, HID/USB/receptores de 2,4 GHz com campos padronizados e UPS/USB. Leitura real do QCY H3 validada localmente; isso não valida modelos proprietários não presentes na máquina.
- **Extensão por navegador**: a seleção do Brave não tenta modificar pastas do Edge ou Chrome. O app detecta execução em App Translocation e pede para mover o .app à pasta definitiva antes de conectar.

**Atualizar:** encerre a versão antiga pelo menu MiniBar → Sair, extraia o novo ZIP, mova MiniBar.app para Aplicativos e abra por essa pasta. Não abra diretamente no ZIP ou em um caminho temporário. Depois selecione Brave em Navegadores e conecte a extensão novamente; recarregue a extensão e a aba de mídia.

Diagnóstico local (apenas nomes e porcentagens, sem endereços Bluetooth): `MiniBar.app/Contents/MacOS/MiniBar --battery-diagnostic`.


## Mudanças da prévia 0.1.2

- Toda abertura inicia o widget horizontal, compacto e expandido, com controles, progresso e bateria. A posição e a escolha de exibir no widget/barra de menus continuam preservadas.
- Expandir/recolher redimensiona a mesma janela e mantém o canto superior direito ancorado; o botão deixa de trocar de lugar durante a interação.
- Botão com área de clique de 28 × 22 pontos, cursor de mão, hover e descrição acessível.
- Posição salva por âncora superior direita e recuperada dentro da área útil, inclusive depois de mudanças de monitor.


## Mudanças da prévia 0.1.3

- Corrigida a sobreposição de capas retangulares (por exemplo, miniaturas de YouTube) sobre o título no horizontal, compacto e padrão. A imagem é recortada dentro do seu quadrado de 48 pontos antes de compor a linha.
- Intervalo de 14 pontos entre os blocos da capa e do texto. Os controles mantêm seu espaço e títulos longos usam reticências.
- O layout vertical mantém seus tamanhos e alinhamento.
- Regressão visual com imagens 16:9 e títulos longos nos dois tamanhos horizontais; o renderizador verifica que a cor da capa não ultrapassa a região reservada à imagem.


### Dispositivos na prévia 0.1.3

- Ícones de fone, teclado, mouse, controle, caixa de som e outros, classificados pelos metadados Bluetooth/HID. O nome completo e o estado aparecem ao passar o cursor; a porcentagem fica junto do ícone. Sem leitura, aparece um traço, sem fingir bateria zero.
- Todos os dispositivos visíveis são exibidos, sem “+1”. A lista quebra em linhas no horizontal e vertical; a janela cresce se necessário.
- Consulta rápida a cada 3 segundos, independente da mídia e do relatório detalhado. Eventos de conexão/desconexão Bluetooth e energia solicitam atualização imediata. HID Feature e relatório completo são consultados em segundo plano; resultados antigos são descartados para aparelhos que saíram da lista conectada.
