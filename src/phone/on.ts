/** Whether this screen is on a phone. The PC says so in the page it hands out, see phone/src/screen.rs. */
export const onPhone = globalThis.document?.documentElement.dataset.on === 'phone'
