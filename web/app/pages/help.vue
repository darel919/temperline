<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
useHead({ title: 'Help · Temperline Web' })
</script>

<template>
  <main id="main" class="help">
    <p><NuxtLink to="/" class="btn">Back to conversion</NuxtLink></p>
    <h1>Help</h1>

    <section>
      <h2>Keep a conversion running</h2>
      <p>
        Most systems stop the job when the tablet locks or the app is switched away. Plug the device in and keep the tab in
        front.
      </p>
      <p>
        While a conversion runs and the tab is visible, the screen is kept awake if Keep the screen awake is on in Settings.
        If the tab stays hidden for more than 30 seconds, the conversion pauses and resumes when you return. Nothing is
        dropped silently.
      </p>
    </section>

    <section>
      <h2>Battery</h2>
      <p>
        On devices that report the battery level, the conversion pauses when the battery falls below 20 percent and it is
        not charging. It resumes when the device is plugged in.
      </p>
    </section>

    <section>
      <h2>Browsers and graphics</h2>
      <p>
        Temperline uses WebGPU where the browser provides it, then WebGL 2, then the processor alone. The Device panel shows
        which path this browser uses and which encoders it reports. The browser decides whether an encode runs on dedicated
        hardware, and the report says which encoder was used.
      </p>
      <p>
        Without WebGPU or WebGL 2, conversion runs on the processor only. It is much slower, and Temperline asks you to
        acknowledge this before the first conversion.
      </p>
    </section>

    <section>
      <h2>Output and storage</h2>
      <p>
        Converted files are named after the original, with a number added if the name is taken, for example
        <code>MVI_0001 2.mp4</code>. Originals are never changed.
      </p>
      <p>
        Before a conversion starts, Temperline checks the free space on this device. A folder output is written through the
        browser's folder access. Where folder access is not available, files download instead.
      </p>
    </section>

    <section>
      <h2>Limits</h2>
      <p>
        The browser sets how much storage a site may use, and some devices have a small limit. A large recording may need
        more space than the browser allows. Split the recording or use the Temperline Mac app.
      </p>
      <p>
        Temperline reads MPEG program streams (.mpg, .mpeg, .vob, .mod and .m2p) with MPEG-2 standard definition video.
        Other files are skipped.
      </p>
    </section>

    <section>
      <h2>Sharing from Files</h2>
      <p>
        Once Temperline is installed to the home screen, it can appear in the share sheet. Shared clips are added to the
        queue. The service worker only receives shared files. It does not cache the app for offline use.
      </p>
    </section>
  </main>
</template>

<style scoped>
.help {
  display: grid;
  flex: 1;
  min-height: 0;
  overflow: auto;
  align-content: start;
  gap: 1.25rem;
  max-width: 46rem;
  width: 100%;
  margin: 0 auto;
  padding: 1.25rem;
}

.help section {
  display: grid;
  gap: 0.5rem;
  padding-top: 1.25rem;
  border-top: 1px solid var(--border);
}

.help h1 {
  font-size: 2rem;
  font-weight: 800;
}

.help p {
  font-size: 1rem;
}

code {
  font-size: 0.9em;
}
</style>
