// Runs before the first paint (a synchronous script in the head, allowed by the page's
// content security policy as a file of the same origin): puts the stored theme's colours on the
// page, so a visitor whose choice differs from the system setting does not see a flash of the
// other theme. The colours are the `background` tokens of src/design-system/theme.ts.
;(function () {
    var backgrounds = { dark: '#0f1114', light: '#f4f5f7' }
    try {
        var stored = window.localStorage.getItem('rauction.theme')
        if (stored !== 'dark' && stored !== 'light') return
        var background = backgrounds[stored]
        document.documentElement.style.backgroundColor = background
        var metas = document.querySelectorAll('meta[name="theme-color"]')
        for (var i = 0; i < metas.length; i++) metas[i].setAttribute('content', background)
    } catch {
        // Storage can be blocked; the stylesheet then follows the system setting.
    }
})()
