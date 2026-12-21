(function () {
  'use strict';

  function clampNumber(value, fallback) {
    return typeof value === 'number' && Number.isFinite(value) ? value : fallback;
  }

  function applyDataTiming(timeSec) {
    var nodes = document.querySelectorAll('[data-start][data-duration]');
    for (var i = 0; i < nodes.length; i += 1) {
      var el = nodes[i];
      var start = parseFloat(el.getAttribute('data-start') || '0');
      var duration = parseFloat(el.getAttribute('data-duration') || '0');
      if (!Number.isFinite(start) || !Number.isFinite(duration)) continue;
      var active = timeSec >= start && timeSec <= start + Math.max(0, duration);
      if (active) {
        el.removeAttribute('data-tc-hidden');
        el.style.visibility = 'visible';
      } else {
        el.setAttribute('data-tc-hidden', '1');
        el.style.visibility = 'hidden';
      }
    }
  }

  function seekTimelines(timeSec) {
    var t = Math.max(0, clampNumber(timeSec, 0));

    if (window.gsap && window.gsap.globalTimeline && typeof window.gsap.globalTimeline.pause === 'function') {
      window.gsap.globalTimeline.pause(t, false);
    }

    var timelines = window.__timelines;
    if (timelines && typeof timelines === 'object') {
      var keys = Object.keys(timelines);
      for (var i = 0; i < keys.length; i += 1) {
        var tl = timelines[keys[i]];
        if (!tl) continue;
        if (typeof tl.pause === 'function') {
          tl.pause(t, false);
        } else if (typeof tl.seek === 'function') {
          tl.seek(t, false);
        }
      }
    }

    applyDataTiming(t);

    if (typeof window.__tcOnSeek === 'function') {
      window.__tcOnSeek(t);
    }

    window.__tcCurrentTimeSec = t;
    return t;
  }

  window.__tcSeek = seekTimelines;

  window.addEventListener('message', function (event) {
    var data = event && event.data;
    if (!data || typeof data !== 'object') return;
    if (data.type === 'tc:seek') {
      var applied = seekTimelines(data.timeSec);
      if (event.source && typeof event.source.postMessage === 'function') {
        event.source.postMessage({ type: 'tc:seek_ack', timeSec: applied }, '*');
      }
    }
  });
})();
