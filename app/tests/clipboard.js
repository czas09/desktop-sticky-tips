// 测试在页面内保存剪贴板内容，既可检查 HTML，也不会读写用户的系统剪贴板。
(() => {
  let items = []
  Object.defineProperty(navigator, 'clipboard', {
    value: {
      async write(next) { items = next },
      async read() { return items },
      async writeText(text) {
        items = [new ClipboardItem({ 'text/plain': new Blob([text], { type: 'text/plain' }) })]
      },
      async readText() {
        return items.length ? (await items[0].getType('text/plain')).text() : ''
      }
    }
  })
})()
