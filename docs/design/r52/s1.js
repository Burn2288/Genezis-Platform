function icon(name) {
  const paths = {
    users: "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2 M13 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0 M17 3.5a4 4 0 0 1 0 7.5 M22 21v-2a4 4 0 0 0-3-3.87",
    project: "M3 7V5a2 2 0 0 1 2-2h5l3 3h6a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z M3 10h18",
    bot: "M12 3v4 M9 3h3 M6 7h12a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2 M2 12v3 M22 12v3 M9 12v2 M15 12v2 M9 17h6",
    shield: "M12 22s8-4 8-11V5l-8-3-8 3v6c0 7 8 11 8 11Z M8.5 12l2.5 2.5 5-5",
    headset: "M3 14v-3a9 9 0 0 1 18 0v6a4 4 0 0 1-4 4h-5 M3 12h4v6H5a2 2 0 0 1-2-2Z M21 12h-4v6h4",
    history: "M3 12a9 9 0 1 0 3-6.7L3 8 M3 3v5h5 M12 7v5l3 2",
    settings: "M10 3h4l.7 2.5 2.3 1.3 2.5-.7 2 3.5-1.8 1.9v2.6l1.8 1.9-2 3.5-2.5-.7-2.3 1.3L14 22h-4l-.7-2.5L7 18.2l-2.5.7-2-3.5 1.8-1.9v-2.6L2.5 9l2-3.5 2.5.7 2.3-1.3Z M15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0",
    search: "M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0 M16 16l6 6",
    help: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0 M9 9a3 3 0 1 1 5 2.2c-1.3 1-2 1.3-2 2.8 M12 17h.01",
    arrow: "M9 5l7 7-7 7",
    chart: "M3 3v18h18 M7 16v-4 M12 16V7 M17 16V4",
    bolt: "M13 2 4 14h7l-1 8 10-13h-8Z",
    access: "M5 10h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2 M7 10V7a5 5 0 0 1 10 0v3 M12 15v2",
    invite: "M15 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2 M12.5 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0 M19 8v6 M16 11h6",
    user: "M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0 M4 21v-2a5 5 0 0 1 5-5h6a5 5 0 0 1 5 5v2",
    plus: "M12 5v14 M5 12h14",
    check: "M5 12l4 4L19 6",
    clock: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0 M12 6v6l4 2",
    sliders: "M3 6h4m4 0h10 M3 12h10m4 0h4 M3 18h6m4 0h8 M7 4v4h4V4Z M13 10v4h4v-4Z M9 16v4h4v-4Z",
    team: "M12 3v4 M5 14v-3h14v3 M12 7v7 M2 14h6v6H2Z M9 14h6v6H9Z M16 14h6v6h-6Z",
    mail: "M3 5h18v14H3Z M3 6l9 7 9-7"
  };
  if (!Object.hasOwn(paths, name)) return "";
  return `<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><path d="${paths[name]}"/></svg>`;
}
