# Everyrust Web View

A plugin that shows a web page inside a screen, and lets the user sign in on a website in the browser,
with what each platform has for it:

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| `WebPage` | `WKWebView` | `WebView` | `<iframe>` |
| `BrowserSignIn` | `ASWebAuthenticationSession` | Auth Tab, or a Custom Tab | The page goes to the website and comes back |

```rust,ignore
use everyrust_web_view::{BrowserSignIn, PageEvent, SignInError, WebPage};

// In `view`:
WebPage::new("https://example.com/terms", "Our terms").height(400).node(Event::Page)

// In `update`:
Event::SignInPressed => return BrowserSignIn::new(url, "com.example.app").request().then_send(Event::SignedIn),
Event::SignedIn(Ok(link)) => model.code = link.query("code").map(str::to_owned),
Event::SignedIn(Err(SignInError::Cancelled)) => {}
Event::Page(PageEvent::Blocked { url }) => return OpenLink::to(url).request().then_send(Event::Opened),
```

## A web page

- **For your own pages,** such as the terms or the help. They run JavaScript, and the user can't
  see the address. Open other websites with `OpenLink` of [`everyrust_share`](../everyrust_share),
  in the browser of the user.
- **The page stays on its website.** A link to another one, or to an app such as `mailto:`, does
  nothing and sends `PageEvent::Blocked`. `.allow("login.example.com")` adds a website. The address
  starts with `https://`, or `http://`. With another one, such as `file:`, the view stays empty.
- **`PageEvent::Loaded`** comes after each page, with its address and title. Back goes back in the
  page: the back button on Android, and a swipe from the edge on iOS.
- **The size:** it takes all the width, and is 480 points high, or what you give to `.height(…)`.
  The page scrolls inside it.
- **In a browser,** it is a frame of another website, so the app can't know its address and title.
  `Loaded` has the address that you gave, and no title, and `Blocked` never comes. Many websites,
  such as Google, can't be shown in a frame, and the browser shows an error there.
- **A page of your app's own origin,** such as `/help` of the website of the app, runs in the frame
  without an origin of its own. So it can't reach into the app, but it also has no cookies or
  storage. A page of another origin, such as `help.example.com`, keeps its own, and the browser keeps
  it away from the app. Put the pages that need to remember something there.
  But that page can still load a page of your app's own origin inside the frame, and that page can
  then reach the app. So in a browser, too, show only pages that you trust.
- **On Android,** it is the `WebView` of the platform, because Material 3 has none of its own. The
  back button goes back in the page first, as in Android's browser.

## Sign in with a browser

This is for OAuth and OpenID Connect, or any website that sends the user back with a link. The user
signs in on the website, in the browser of the platform, with what it knows, such as a password
manager. Your app never sees the password. Most websites don't allow this in a `WebPage`.

1. Make the link to the website. With OAuth, it has your `client_id`, a random `state`, the
   `redirect_uri`, and for an app also a
   [PKCE](https://www.rfc-editor.org/rfc/rfc7636) `code_challenge`.
2. The answer is the link that the website sent the user back with. Give the `code` to your server.
   **The code proves nothing** until your server has changed it for a token.

If the link to the website has a `state`, the answer must have the same one, and the scheme that
you gave. Else it is `SignInError::NotOurs`, because somebody else may have started it. Always add a
`state`.

`SignInError::Cancelled` means that the user closed the browser. `SignInError::Refused` means that the
website sent `error`, such as `access_denied` if the user said no.

### The address to come back to

Give the website two `redirect_uri`, and the link the one for the platform:

- **iOS and Android:** a scheme of your app, such as `com.example.app:/signed-in`. Take your bundle id
  or package name, so that no other app has it. Give the scheme without `:` to `BrowserSignIn::new`.
- **A browser:** an address of your website, such as `https://example.com/signed-in`, and for tests
  `http://localhost:8080/signed-in`, or the port that you give with `--port`.

**iOS** needs nothing else. The sheet of Safari closes when the website opens the scheme. Without
`.private()`, iOS first asks the user if the app may use the website.

**Android** opens an Auth Tab, which closes when the website opens the scheme. That is what Google
asks apps to use for sign-in now. A browser without it, such as an old Chrome or Firefox, opens a
Custom Tab, and Android opens the scheme.

> [!IMPORTANT]
> **Add `BrowserRedirect` to your manifest.** Without it, the sign-in works with an Auth Tab, but
> with a Custom Tab the user signs in and the answer never comes back. Put this in the
> `<application>` of `AndroidManifest.xml`, with your scheme in place of `com.example.app`:

```xml
<activity
    android:name="com.everyrust.webview.BrowserRedirect"
    android:exported="true">
    <intent-filter>
        <action android:name="android.intent.action.VIEW" />
        <category android:name="android.intent.category.DEFAULT" />
        <category android:name="android.intent.category.BROWSABLE" />
        <data android:scheme="com.example.app" />
    </intent-filter>
</activity>
```

It is `exported`, so any app can send it a link. That is why the answer must have the `state`.
Use another scheme than that of [the links of your app](../docs/links.md), or the user can get a
question which app to open.

**A browser** goes to the website, and the page of your app is gone. The request gives no answer.
The website opens your app again with the link, which the app gets as its `link` event. Give that to
`BrowserSignIn::check`, with the `state` that you started with:

```rust,ignore
everyrust_ui::export_app!(MyApp, link = Event::LinkOpened);

Event::LinkOpened(link) if link.path() == ["signed-in"] => {
    let done = BrowserSignIn::check(link, &model.state);
    return self.update(Event::SignedIn(done), model);
}
```

The app starts from the beginning then, so keep the `state` and the PKCE verifier in
[`Storage`](../everyrust_ui/README.md#http-and-storage) before you start.

### Try it

[`examples/sign-in`](../examples/sign-in) has a button for a pretend OAuth server of
[WireMock](https://oauth.wiremockapi.cloud), which takes any email and password:

```text
https://oauth.wiremockapi.cloud/oauth/authorize?response_type=code&scope=openid&client_id=everyrust&state=…&redirect_uri=…
```

## Add it to an app

Follow the [steps for a plugin](../everyrust_share/README.md#add-it-to-an-app), with these names:

| | |
| --- | --- |
| `Cargo.toml` | `everyrust_web_view` |
| `apple/project.yml` | `EveryrustWebView`, in `swift/EveryrustWebView` |
| `AppMain.swift` | `import EveryrustWebView`, `WebViewPlugin()` |
| Gradle | `:everyrust-web-view`, in `android/everyrust-web-view` |
| `MainActivity.kt` | `import com.everyrust.webview.WebViewPlugin`, `WebViewPlugin()` |
| `AndroidManifest.xml` | For `BrowserSignIn`, [the `BrowserRedirect` activity](#the-address-to-come-back-to), with your scheme |

[`examples/sign-in`](../examples/sign-in) uses both parts.

## Limits

- No JavaScript between the page and the app, no cookies from the app, and no downloads. The page
  can't open files of the app, or a `javascript:` link.
- In a browser, a page of another origin can load a page of the app's own origin in the frame, and
  so reach the app. Show only pages that you trust.
- A page can't open a new window. On iOS and Android, such a link opens in the same place.
- On iOS, the scheme of `BrowserSignIn` can't be `https`. That needs the associated domains of the
  website, and is not done yet.
- If Android ends the app while the browser is open, the app starts from the beginning, and the
  answer is lost.
