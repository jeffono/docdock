# DocDock

[English](README.md) | Português (Brasil)

O DocDock é um painel lateral para Windows que se oculta automaticamente e mantém notas Markdown, imagens e páginas da web sempre à mão. Suas notas são arquivos `.md` comuns em uma pasta escolhida por você.

- Crie, edite e pesquise notas com salvamento automático; cole imagens nas notas.
- Fixe notas e páginas da web, navegue no painel e salve páginas como notas.
- Reúna as tarefas em Markdown das suas notas, com prazos e repetições no formato do Obsidian Tasks.
- Organize notas em pastas, mova ou renomeie e exclua para a Lixeira.
- Escolha o lado, a largura e o tema do painel; navegue com atalhos de teclado.

## Instalação

O DocDock requer Windows 10 ou 11. Versões anteriores à 1.0 ainda não são estáveis: faça backup das suas notas antes de experimentá-lo. Baixe `DocDock_<version>_x64-setup.exe` em [GitHub Releases](https://github.com/jeffono/docdock/releases) e execute o instalador. Ele instala para o usuário atual, sem exigir administrador, e baixa o Microsoft Edge WebView2 se estiver faltando.

O instalador não tem assinatura de código. Se o Windows SmartScreen exibir “O Windows protegeu o computador”, selecione **Mais informações** e depois **Executar assim mesmo**. O DocDock procura atualizações ao iniciar, a cada seis horas e quando o Windows sai da suspensão, e as baixa em segundo plano; quando uma estiver pronta, escolha **Atualização disponível — reiniciar** no menu da bandeja ou **Reiniciar para atualizar** em Preferências > Sobre. Sair normalmente não a instala.

## Primeiros passos

Abra o DocDock e escolha uma pasta para suas notas. Leve o ponteiro à borda direita da tela: uma aba do DocDock aparece perto do meio, e tocar a borda ao lado dela abre o painel. Um movimento rápido até a borda abre na hora. Você também pode pressionar **Ctrl+Alt+Espaço**, que pode ser alterado em Preferências > Atalhos. O menu da bandeja permite mudar o lado, iniciar o DocDock com o Windows, instalar uma atualização ou sair. Use o alfinete do painel para mantê-lo aberto e a engrenagem para alterar as preferências. Pressione **Ctrl+/** para ver os atalhos.

Para incorporar um arquivo local, use a sintaxe de imagem do Markdown, como
`![Relatório](attachments/relatorio.pdf)`. Use caminhos relativos à pasta da nota. Imagens
aparecem na nota, áudio e vídeo têm controles de reprodução, CSV mostra uma prévia em tabela e
o cartão de PDF abre o arquivo no aplicativo padrão. Para encontrar arquivos em pastas
`attachments` que nenhuma nota usa, abra **Preferências > Lixeira**.

## Privacidade

As notas são armazenadas localmente na pasta escolhida. O DocDock não tem telemetria. Ao procurar atualizações, ele consulta o GitHub para saber se há uma versão nova. A navegação e as sugestões de pesquisa acessam os sites e o provedor de busca usados por você. Para bloquear anúncios e rastreadores nas páginas, o DocDock baixa listas de filtros públicas de `easylist.to` e `secure.fanboy.co.nz` a cada quatro dias, aproximadamente, sem cookies.

### Protegendo notas com Cryptomator

Um cofre opcional do [Cryptomator](https://cryptomator.org) criptografa as notas para sincronização na nuvem e ajuda a protegê-las se o dispositivo for roubado enquanto o cofre estiver bloqueado. O DocDock não armazena conteúdo das notas fora da pasta de notas.

1. No Cryptomator, crie um cofre dentro da pasta sincronizada com a nuvem e desbloqueie-o.
2. No DocDock, escolha uma pasta **dentro do cofre montado** como pasta de notas.
3. Opcionalmente, selecione o arquivo `vault.cryptomator` do cofre nas Preferências. A ação **Desbloquear** do painel abre esse arquivo no Cryptomator. O desbloqueio com Windows Hello é configurado no Cryptomator.

Após atualizar, confirme a pasta de notas uma vez com **Usar esta pasta** (ou escolha-a novamente), se solicitado. **Desbloquear** também aparece ao lado de uma nota com texto não salvo.

Enquanto o cofre está bloqueado, o DocDock mostra a pasta de notas como indisponível e nunca a recria. O texto não salvo fica na memória, com um aviso, e é salvo quando o cofre volta a ficar disponível; mantenha o DocDock aberto até o salvamento. Excluir num cofre, que não tem Lixeira do Windows, move a nota ou pasta para uma lixeira dentro da pasta de notas: ela fica lá, criptografada e sincronizada com o cofre, por 30 dias, e depois o DocDock a exclui. Restaure itens, ou esvazie a lixeira para removê-los de uma vez, em Preferências > Lixeira. O DocDock também solicita ao Windows que oculte o painel das capturas de tela (sem garantia em todos os casos) e mantém as cópias de notas fora do histórico e da sincronização da área de transferência.

**Mover notas existentes para um cofre não remove versões anteriores sem criptografia do histórico de versões ou da lixeira do provedor de nuvem, nem dos backups.** Apague também essas cópias anteriores ou comece com notas novas no cofre.

Use **Ctrl+1…5** para selecionar Notas, Tarefas, Scratchpad, Clipboard ou Navegador, ou **Ctrl+Tab** para alternar abas. No editor, **Ctrl+Alt+1…6** alterna títulos, **Ctrl+Alt+0** volta a parágrafo e **Ctrl+Alt+8 / 7 / 9** alternam listas com marcadores, numeradas e de tarefas; AltGr+dígitos continua digitando os caracteres habituais. Em painéis estreitos, role as abas pelas setas nas bordas ou arrastando.

## Desenvolvimento

Instale Node 24, pnpm, Rust via rustup e as Ferramentas de Build C++ do Visual Studio. Em seguida, execute:

```sh
pnpm install
pnpm tauri dev
```

Consulte [AGENTS.md](AGENTS.md) para instruções de contribuição e a tabela de comandos. Execute `pnpm check` antes de integrar alterações.

## Licença

[MIT](LICENSE)
