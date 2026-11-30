/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: {
    extend: {
      colors: {
        felt: {
          50: '#eef7f1',
          700: '#14532d',
          800: '#0f3d22',
          900: '#0b2e19',
          950: '#06190e',
        },
      },
      fontFamily: {
        card: ['Georgia', 'serif'],
      },
    },
  },
  plugins: [],
};
