// Image fallback: website images come from CloudFront, S3 or this app, as
// picked by the server's last check (src/domain/web_images.rs). When a
// CloudFront or S3 image fails to load anyway (an outage since that check, a
// missing object), show the repo copy in assets/static/images/web instead,
// which the app serves at /static/images/web/<key>.
//
// That folder mirrors the replicapixel-web bucket: gallery/, others/ and
// packs/<pack>/. Load this script without defer/async in <head>, before any
// <img>, so no image can fail before the listener exists. It listens on window
// in the capture phase because an <img>'s "error" event does not bubble; that
// also covers images added later (htmx swaps, the studio app).
(function () {
  "use strict";

  var LOCAL_BASE = "/static/images/web/";

  // https://d2npyy9ae7osp9.cloudfront.net/<key>
  // https://replicapixel-web.s3.amazonaws.com/<key>
  // https://replicapixel-web.s3.<region>.amazonaws.com/<key> (and s3-<region>)
  var REMOTE =
    /^https?:\/\/(?:d2npyy9ae7osp9\.cloudfront\.net|replicapixel-web\.s3(?:[.-][a-z0-9-]+)*\.amazonaws\.com)\/((?:gallery|others|packs)\/[^?#]+)/;

  function localCopy(url) {
    var match = REMOTE.exec(url || "");
    if (!match) return null;
    // S3 reads "+" in a URL path as a space (packs/sexy+halloween/ is the
    // folder "sexy halloween"); the local server does not, so encode it.
    return LOCAL_BASE + match[1].replace(/\+/g, "%20");
  }

  window.addEventListener(
    "error",
    function (event) {
      var img = event.target;
      // The marker stops a loop when the local copy is missing as well.
      if (!img || img.tagName !== "IMG" || img.hasAttribute("data-local-fallback")) return;
      var local = localCopy(img.currentSrc || img.src);
      if (!local) return;
      img.setAttribute("data-local-fallback", "");
      img.removeAttribute("srcset");
      img.src = local;
    },
    true
  );
})();
