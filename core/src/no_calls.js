// Web pages written by a model could send data out through the part of a browser made for video
// calls, whatever rules the page has. Nothing in Prometheus uses it, so it is taken away from every
// frame before anything in it runs.
delete window.RTCPeerConnection
delete window.webkitRTCPeerConnection
